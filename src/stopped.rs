//! What `run` and `wait` say when a signal stops them (docs/features/run.md, "When it is stopped").
//!
//! The signal is handled right where it comes, by a handler that never returns. So nothing has to wait for
//! it, whatever this process is blocked in: the lock, a daemon that does not answer, a copy of a log. A thread
//! that waits for signals would need them blocked everywhere else, and a program that is started would inherit
//! that. It does not inherit a handler: the system sets a signal with one back to its usual action.
//!
//! A handler can interrupt anything, also an allocation or a write to stderr that holds a lock. So what runs
//! in one here only loads atomics, reads a line that was made before, and calls what POSIX lists as
//! async-signal-safe: `poll`, `write`, `alarm`, `signal`, `raise`, `pthread_sigmask`, `_exit`.
use crate::out;
use libc::c_int;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicPtr, Ordering};

/// What a harness, a terminal or a person stops a command with. KILL cannot be caught.
const STOPS: [c_int; 3] = [libc::SIGTERM, libc::SIGINT, libc::SIGHUP];

/// What the handler writes. It is never freed, because the handler can run at any time.
static LINE: AtomicPtr<String> = AtomicPtr::new(std::ptr::null_mut());
/// The signal that is being handled.
static SIGNAL: AtomicI32 = AtomicI32::new(0);
/// Whether the time for the write was up once already.
static LATE: AtomicBool = AtomicBool::new(false);

/// As long as it lives, a signal that stops this process has it say that the task goes on. There is one at a
/// time.
pub struct Line(Vec<(c_int, libc::sigaction)>);

impl Line {
    pub fn of(id: u64) -> Line {
        let mut before = vec![];
        // The kernel ends the daemon and the job of a container with process 1, so the line would be wrong. It
        // also keeps from process 1 each signal that has no handler, and that stays so.
        if std::process::id() == 1 {
            return Line(before);
        }
        let line = format!(
            "qrun: stopped waiting; task {id} goes on: qrun wait {id} prints its result, qrun cancel {id} \
             ends it\n"
        );
        LINE.store(Box::into_raw(Box::new(line)), Ordering::SeqCst);
        for signal in STOPS {
            // SAFETY: a `sigaction` of zeros is valid, and so are the pointers. The handler is ready to run.
            unsafe {
                let mut old: libc::sigaction = std::mem::zeroed();
                let known = libc::sigaction(signal, std::ptr::null(), &mut old) == 0;
                // Ignored since before this program started, as `nohup` does.
                if !known || old.sa_sigaction == libc::SIG_IGN {
                    continue;
                }
                let mut new: libc::sigaction = std::mem::zeroed();
                new.sa_sigaction = stopped as extern "C" fn(c_int) as *const () as usize;
                // `timeout` sends its signal twice. The second one waits until the line is written, and the
                // process ends then. With TTOU blocked, a terminal takes the line also from the background.
                libc::sigemptyset(&mut new.sa_mask);
                for held in STOPS.into_iter().chain([libc::SIGTTOU]) {
                    libc::sigaddset(&mut new.sa_mask, held);
                }
                if libc::sigaction(signal, &new, std::ptr::null_mut()) == 0 {
                    before.push((signal, old));
                }
            }
        }
        Line(before)
    }
}

impl Drop for Line {
    fn drop(&mut self) {
        for (signal, old) in &self.0 {
            // SAFETY: the system gave this action for this signal.
            unsafe { libc::sigaction(*signal, old, std::ptr::null_mut()) };
        }
    }
}

extern "C" fn stopped(signal: c_int) {
    SIGNAL.store(signal, Ordering::SeqCst);
    // SAFETY: the line is there before the handler is, and stays.
    if let Some(line) = unsafe { LINE.load(Ordering::SeqCst).as_ref() } {
        if out::stderr_takes_now() {
            write(line);
        }
    }
    end(signal)
}

/// stderr takes the line at once, unless another process has filled it since it was asked. Then the write
/// blocks, and ALRM ends this process a second later.
fn write(line: &str) {
    limit();
    // SAFETY: the pointer and the length are those of the line.
    unsafe { libc::write(libc::STDERR_FILENO, line.as_ptr().cast(), line.len()) };
}

fn limit() {
    // SAFETY: no memory is touched. ALRM is used for nothing else in qrun.
    unsafe {
        libc::signal(
            libc::SIGALRM,
            too_late as extern "C" fn(c_int) as *const () as usize,
        );
        unblock(libc::SIGALRM);
        libc::alarm(1);
    }
}

/// The second can also be over because this process got no time on a busy machine, and the line may not be
/// written yet. So if stderr takes it now, the write goes on: `signal` has it start again. That is granted
/// once, because on macOS a pipe can say that it takes a line, and then block, when the system is short of
/// memory for pipes.
extern "C" fn too_late(_: c_int) {
    if !LATE.swap(true, Ordering::SeqCst) && out::stderr_takes_now() {
        // SAFETY: no memory is touched.
        unsafe { libc::alarm(1) };
        return;
    }
    end(SIGNAL.load(Ordering::SeqCst))
}

/// End by the signal, as without a handler, so that the caller sees what it was.
fn end(signal: c_int) -> ! {
    // SAFETY: no memory is touched.
    unsafe {
        libc::signal(signal, libc::SIG_DFL);
        libc::raise(signal);
        // It was held back until now.
        unblock(signal);
        // Not reached: the usual action of each of these signals ends the process.
        libc::_exit(128 + signal)
    }
}

/// Let a signal through to this thread.
fn unblock(signal: c_int) {
    // SAFETY: a set of zeros is valid memory for the call that empties it.
    unsafe {
        let mut set: libc::sigset_t = std::mem::zeroed();
        libc::sigemptyset(&mut set);
        libc::sigaddset(&mut set, signal);
        libc::pthread_sigmask(libc::SIG_UNBLOCK, &set, std::ptr::null_mut());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use std::os::fd::AsRawFd;
    use std::os::unix::process::ExitStatusExt;
    use std::process::{Child, Command, ExitStatus, Stdio};
    use std::time::{Duration, Instant};

    fn actions() -> [usize; 3] {
        STOPS.map(|signal| {
            // SAFETY: as in `Line::of`.
            unsafe {
                let mut now: libc::sigaction = std::mem::zeroed();
                libc::sigaction(signal, std::ptr::null(), &mut now);
                now.sa_sigaction
            }
        })
    }

    /// How a program ends that sends itself each of the signals. It would go on if it had inherited that one is
    /// ignored or blocked.
    fn stopped_programs() -> [(ExitStatus, Vec<u8>); 3] {
        STOPS.map(|signal| {
            let script = format!("kill -{signal} $$; echo goes on");
            let o = Command::new("sh").args(["-c", &script]).output().unwrap();
            (o.status, o.stdout)
        })
    }

    #[test]
    fn a_program_that_is_started_meanwhile_is_stopped_as_usual() {
        let before = (actions(), stopped_programs());
        let line = Line::of(12);
        assert_ne!(actions(), before.0, "no handler");
        assert_eq!(stopped_programs(), before.1);
        drop(line);
        assert_eq!(actions(), before.0);
    }

    const CHILD: &str = "QRUN_TEST_STOPPED";

    /// This test again, in a process of its own that has `CHILD`.
    fn child(name: &str, stderr: impl Into<Stdio>) -> Child {
        Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "--nocapture", &format!("stopped::tests::{name}")])
            .env(CHILD, "1")
            .stdout(Stdio::null())
            .stderr(stderr)
            .spawn()
            .unwrap()
    }

    /// The process got no time for a second, just before the write. Here ALRM comes at that point by itself.
    #[test]
    fn a_line_that_comes_late_is_written_if_stderr_takes_it() {
        if std::env::var_os(CHILD).is_some() {
            SIGNAL.store(libc::SIGTERM, Ordering::SeqCst);
            limit();
            // SAFETY: the handler is there, and the text is valid.
            unsafe {
                // The real one must not come as well on a slow machine: only one is forgiven.
                libc::alarm(0);
                libc::raise(libc::SIGALRM);
                libc::write(libc::STDERR_FILENO, "a line\n".as_ptr().cast(), 7);
            }
            end(libc::SIGTERM)
        }
        let name = "a_line_that_comes_late_is_written_if_stderr_takes_it";
        let o = child(name, Stdio::piped()).wait_with_output().unwrap();
        assert_eq!(o.status.signal(), Some(libc::SIGTERM), "{}", o.status);
        assert_eq!(String::from_utf8_lossy(&o.stderr), "a line\n");
    }

    /// Another process fills stderr after it was asked whether it takes the line: here it was full already.
    #[test]
    fn a_line_that_blocks_ends_the_process_all_the_same() {
        if std::env::var_os(CHILD).is_some() {
            SIGNAL.store(libc::SIGTERM, Ordering::SeqCst);
            write("a line\n");
            unreachable!("the pipe took it");
        }
        let (_reader, mut writer) = std::io::pipe().unwrap();
        // SAFETY: the number is that of an open file.
        let set = |flags: c_int| unsafe { libc::fcntl(writer.as_raw_fd(), libc::F_SETFL, flags) };
        assert_eq!(set(libc::O_NONBLOCK), 0);
        for size in [4096, 1] {
            while (&writer).write(&vec![b'x'; size]).is_ok() {}
        }
        assert_eq!(set(0), 0);
        writer.flush().unwrap();
        let mut child = child("a_line_that_blocks_ends_the_process_all_the_same", writer);
        let deadline = Instant::now() + Duration::from_secs(60);
        let status = loop {
            match child.try_wait().unwrap() {
                Some(status) => break status,
                None if Instant::now() > deadline => {
                    child.kill().unwrap();
                    panic!("still running");
                }
                None => std::thread::sleep(Duration::from_millis(20)),
            }
        };
        assert_eq!(status.signal(), Some(libc::SIGTERM), "{status}");
    }
}
