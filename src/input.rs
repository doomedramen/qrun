//! What waits in the standard input of a command that queues a job. The job gets none of it, so a script that was
//! handed over there would never run, and the job would still end well (docs/features/run.md, "Standard input").
use std::os::fd::RawFd;
use std::time::{Duration, Instant};

/// How long a pipe or a socket is looked at. It may hold up a command by 0.1 s, and a timer can come late.
const LOOK: Duration = Duration::from_millis(90);

/// How often a pipe that holds data is asked whether its writer is gone. macOS cannot wait for that alone.
const STEP: Duration = Duration::from_millis(5);

#[derive(Debug, PartialEq)]
pub enum Input {
    /// Nothing was seen. That a slow writer sends something later is not noticed.
    Nothing,
    /// Data, and somebody can still write more. That may be a harness that feeds its shell line by line: what waits is
    /// then the next command of that shell, and not for the job.
    Fed,
    /// Data, and all of it is there: a file, a here-document, or a pipe whose writer is gone.
    Whole,
}

/// Look at an open file, without taking anything from it.
pub fn look(fd: RawFd) -> Input {
    // SAFETY: `stat` is plain numbers, and valid for the call to fill in. A number that is not open is an error.
    let mut stat: libc::stat = unsafe { std::mem::zeroed() };
    if unsafe { libc::fstat(fd, &raw mut stat) } != 0 {
        return Input::Nothing;
    }
    match stat.st_mode & libc::S_IFMT {
        libc::S_IFREG => file(fd, stat.st_size),
        libc::S_IFIFO | libc::S_IFSOCK => stream(fd),
        _ => Input::Nothing,
    }
}

fn file(fd: RawFd, size: libc::off_t) -> Input {
    // SAFETY: neither call takes a pointer, and neither changes anything.
    let (flags, at) = unsafe {
        (
            libc::fcntl(fd, libc::F_GETFL),
            libc::lseek(fd, 0, libc::SEEK_CUR),
        )
    };
    let readable = flags != -1 && flags & libc::O_ACCMODE != libc::O_WRONLY;
    match readable && (0..size).contains(&at) {
        true => Input::Whole,
        false => Input::Nothing,
    }
}

fn stream(fd: RawFd) -> Input {
    // For a socket whose other side has only shut down its half, Linux says no POLLHUP.
    #[cfg(target_os = "linux")]
    const GONE: libc::c_short = libc::POLLHUP | libc::POLLRDHUP;
    #[cfg(not(target_os = "linux"))]
    const GONE: libc::c_short = libc::POLLHUP;
    let end = Instant::now() + LOOK;
    loop {
        let left = end.saturating_duration_since(Instant::now());
        let mut from = libc::pollfd {
            fd,
            events: libc::POLLIN | GONE,
            revents: 0,
        };
        // SAFETY: one valid place, as the number says.
        unsafe { libc::poll(&raw mut from, 1, left.as_millis() as libc::c_int) };
        let gone = from.revents & GONE != 0;
        if !gone && !left.is_zero() {
            // With data there, the next `poll` would not wait.
            if from.revents != 0 {
                std::thread::sleep(STEP.min(left));
            }
            continue;
        }
        let mut bytes: libc::c_int = 0;
        // SAFETY: the call fills in one valid `int`.
        let known = unsafe { libc::ioctl(fd, libc::FIONREAD, &raw mut bytes) } == 0;
        return match known && bytes > 0 {
            true if gone => Input::Whole,
            true => Input::Fed,
            false => Input::Nothing,
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::{File, OpenOptions};
    use std::io::{Read, Seek, SeekFrom, Write};
    use std::net::Shutdown;
    use std::os::fd::AsRawFd;
    use std::os::unix::net::UnixStream;

    /// Runs itself again in a process of its own. A child that another test starts beside this one holds the
    /// writer too, until it has become its program, and the pipe is not whole before that.
    #[test]
    fn a_pipe_is_whole_only_once_its_writer_is_gone() {
        const CHILD: &str = "QRUN_TEST_PIPE";
        if std::env::var_os(CHILD).is_none() {
            let o = std::process::Command::new(std::env::current_exe().unwrap())
                .args(["--exact", "--nocapture"])
                .arg("input::tests::a_pipe_is_whole_only_once_its_writer_is_gone")
                .env(CHILD, "1")
                .output()
                .unwrap();
            let text = String::from_utf8_lossy(&o.stdout) + String::from_utf8_lossy(&o.stderr);
            assert!(o.status.success() && text.contains("1 passed"), "{text}");
            return;
        }
        let (mut from, mut to) = std::io::pipe().unwrap();
        assert_eq!(look(from.as_raw_fd()), Input::Nothing);
        to.write_all(b"a script").unwrap();
        assert_eq!(look(from.as_raw_fd()), Input::Fed);
        drop(to);
        assert_eq!(look(from.as_raw_fd()), Input::Whole);
        // Nothing was taken from it.
        let mut text = String::new();
        from.read_to_string(&mut text).unwrap();
        assert_eq!(text, "a script");
        assert_eq!(look(from.as_raw_fd()), Input::Nothing);
    }

    #[test]
    fn a_socket_is_whole_once_nobody_can_write_to_it() {
        let (from, mut to) = UnixStream::pair().unwrap();
        assert_eq!(look(from.as_raw_fd()), Input::Nothing);
        to.write_all(b"a script").unwrap();
        assert_eq!(look(from.as_raw_fd()), Input::Fed);
        // This holds for every process that has the writer, unlike closing it.
        to.shutdown(Shutdown::Write).unwrap();
        assert_eq!(look(from.as_raw_fd()), Input::Whole);
        drop(to);
        assert_eq!(look(from.as_raw_fd()), Input::Whole);
    }

    #[test]
    fn a_file_counts_from_where_it_is_read() {
        let path = std::env::temp_dir().join(format!("q-input-{}", std::process::id()));
        std::fs::write(&path, "").unwrap();
        let mut file = File::open(&path).unwrap();
        assert_eq!(look(file.as_raw_fd()), Input::Nothing);
        std::fs::write(&path, "a script").unwrap();
        assert_eq!(look(file.as_raw_fd()), Input::Whole);
        assert_eq!(file.stream_position().unwrap(), 0);
        file.seek(SeekFrom::End(0)).unwrap();
        assert_eq!(look(file.as_raw_fd()), Input::Nothing);
        // `0>>file`: nobody can read from it.
        let log = OpenOptions::new().append(true).open(&path).unwrap();
        assert_eq!(look(log.as_raw_fd()), Input::Nothing);
        std::fs::remove_file(&path).unwrap();
    }

    #[test]
    fn what_is_no_file_pipe_or_socket_holds_nothing() {
        let null = File::open("/dev/null").unwrap();
        assert_eq!(look(null.as_raw_fd()), Input::Nothing);
        let directory = File::open("/").unwrap();
        assert_eq!(look(directory.as_raw_fd()), Input::Nothing);
        assert_eq!(look(-1), Input::Nothing);
    }
}
