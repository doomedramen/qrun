//! The processes of a job that is ended while it runs, also those that `timeout` or a test runner has put
//! into a process group of their own
//! ([decision](../docs/decisions/2026-12-24-which-processes-belong-to-a-job.md)).
//!
//! They are the job's process group, what these processes have started, and every group that one of them
//! leads, as long as it is in the session of the job. A process that has a session of its own (`setsid`) has
//! detached itself, and so have those that it starts.
//!
//! A number can be given to another process at any time, so each process is known by its number and its
//! start, and is looked at again right before a signal. A whole process group gets one only while the
//! process that leads it, and so keeps its number, is still the one that was found.
use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::time::{Duration, Instant};

const POLL: Duration = Duration::from_millis(1);

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum State {
    Runs,
    Stopped,
    /// Linux: in a call to the system that a signal does not interrupt, as a parent in `vfork` is until its child
    /// goes on. It takes a signal it was sent before it does anything else, so it starts nothing.
    Waits,
    /// Only its exit code is left. Its number is not given out before its parent has read that.
    Ended,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Process {
    pub pid: i32,
    pub parent: i32,
    pub group: i32,
    /// In a unit of the platform's own.
    pub start: u64,
    pub state: State,
}

/// A process of a job, as `stop` found it.
#[derive(Clone, Copy, Debug)]
struct Member {
    process: Process,
    /// The process that it was found by, or `None` for one of the job's own group.
    by: Option<Process>,
    /// The system does not let us send it a signal.
    refused: bool,
}

#[cfg(not(target_os = "macos"))]
pub use platform::state;
pub use platform::{all, look};

#[cfg(test)]
thread_local! {
    /// A process that acts as if it were another user's, and leads a process group.
    pub static REFUSES: std::cell::Cell<i32> = const { std::cell::Cell::new(0) };
    /// How long it takes from the list of the processes to the first look at one of them.
    static SLOW: std::cell::Cell<Duration> = const { std::cell::Cell::new(Duration::ZERO) };
}

fn own_pid() -> i32 {
    // SAFETY: no preconditions.
    unsafe { libc::getpid() }
}

fn session(pid: i32) -> Option<i32> {
    // SAFETY: no pointers.
    Some(unsafe { libc::getsid(pid) }).filter(|s| *s >= 0)
}

/// The process as it is now, if the number still belongs to it.
fn again(p: &Process) -> Option<Process> {
    look(p.pid).filter(|now| now.start == p.start)
}

fn lives(p: &Process) -> bool {
    again(p).is_some_and(|now| now.state != State::Ended)
}

/// Send a signal to a process that is still the one that was found. False if the system refuses it, as for
/// a process of another user. Never to this process, which can be a part of the job that it cancels.
pub fn signal(p: &Process, signal: i32) -> bool {
    if p.pid <= 1 || p.pid == own_pid() || !lives(p) {
        return true;
    }
    #[cfg(test)]
    if REFUSES.get() == p.pid {
        return false;
    }
    // SAFETY: no pointers, and the number is that of one process.
    let r = unsafe { libc::kill(p.pid, signal) };
    r == 0 || io::Error::last_os_error().raw_os_error() != Some(libc::EPERM)
}

/// Send a signal to the whole process group that this process leads, also to those in it that no list has shown:
/// one that starts the next and ends, over and over, can be gone each time it is looked at. Not to the
/// group of the job, whose first process ends last, and not to our own.
fn signal_group(leader: &Process, job: i32, signal: i32) {
    let group = leader.pid;
    // SAFETY: no preconditions.
    let own = unsafe { libc::getpgrp() };
    if group <= 1 || group == job || group == own {
        return;
    }
    #[cfg(test)]
    if REFUSES.get() == group {
        return;
    }
    // Also if it has ended: it keeps the number until its parent has read the exit code.
    if again(leader).is_some_and(|now| now.group == group) {
        // SAFETY: no pointers, and the number is that of one process group.
        unsafe { libc::kill(-group, signal) };
    }
}

/// The processes in `all` that belong to the job with the process group `job`, each one after the one it was
/// found by, which is `None` for those of the job's own group. `inside` says whether a process is in the
/// session of the job.
fn members(
    all: &[Process],
    job: i32,
    inside: impl Fn(&Process) -> bool,
) -> Vec<(Process, Option<Process>)> {
    let mut found: BTreeMap<i32, Process> = BTreeMap::new();
    let mut members = vec![];
    loop {
        let before = members.len();
        for p in all {
            let leader = || found.get(&p.group).filter(|l| l.pid == l.group);
            let by = match found.get(&p.parent).or_else(leader) {
                _ if found.contains_key(&p.pid) => continue,
                _ if p.group == job => None,
                None => continue,
                by => by.copied(),
            };
            if p.pid > 1 && inside(p) {
                found.insert(p.pid, *p);
                members.push((*p, by));
            }
        }
        if members.len() == before {
            return members;
        }
    }
}

/// Whether the process still is what `members` took it for. Asked in this order, `by` was the same process
/// all the time, so the number of the parent or group meant this one.
fn confirmed(p: &Process, by: Option<&Process>) -> bool {
    let same = |now: Process| match by {
        Some(by) => now.parent == by.pid || now.group == by.pid,
        None => now.group == p.group,
    };
    again(p).is_some_and(same) && by.is_none_or(|by| again(by).is_some())
}

/// Stop every process of the job, so that none of them can start another one, and return them, each one
/// after the one that it was found by.
fn stop(
    job: i32,
    is_job: &dyn Fn(&[Process]) -> bool,
    deadline: Instant,
) -> io::Result<Vec<Member>> {
    let mut stopped: Vec<Member> = vec![];
    loop {
        // Before the list is made: one that still ran then may have started another one unseen.
        let runs = |m: &Member| {
            let now = again(&m.process).filter(|p| !m.refused && p.pid != own_pid());
            now.is_some_and(|now| now.state == State::Runs)
        };
        let calm = !stopped.iter().any(runs);
        let all = match all() {
            Err(e) if stopped.is_empty() => return Err(e),
            // What has been stopped must not stay so.
            Err(_) => return Ok(stopped),
            Ok(all) => all,
        };
        #[cfg(test)]
        std::thread::sleep(SLOW.get());
        let group = all.iter().filter(|p| p.group == job).copied();
        let group: Vec<Process> = group.filter(|p| p.state != State::Ended).collect();
        let Some(first) = group.first().filter(|_| is_job(&group)) else {
            return Ok(stopped);
        };
        let of_job = session(first.pid);
        let inside =
            |p: &Process| p.state == State::Ended || of_job.is_some() && session(p.pid) == of_job;
        let members = members(&all, job, inside);
        let mut new = false;
        let mut groups = BTreeSet::new();
        for (p, by) in &members {
            let known = |m: &Member| (m.process.pid, m.process.start) == (p.pid, p.start);
            if stopped.iter().any(known) {
                continue;
            }
            if confirmed(p, by.as_ref()) {
                let refused = !signal(p, libc::SIGSTOP);
                stopped.push(Member {
                    process: *p,
                    by: *by,
                    refused,
                });
            } else if p.state == State::Ended {
                continue;
            }
            // Also one that is gone by now: it may have started another one after the list was made.
            new = true;
            groups.insert(p.group);
        }
        for (p, by) in &members {
            if p.pid == p.group && groups.contains(&p.group) && confirmed(p, by.as_ref()) {
                signal_group(p, job, libc::SIGSTOP);
            }
        }
        if calm && !new || Instant::now() > deadline {
            return Ok(stopped);
        }
        if !new {
            std::thread::sleep(POLL);
        }
    }
}

/// Kill the stopped processes, each one once those that were found by it are gone, so that these can be found
/// again as long as they live. Returns one that cannot be ended. If it is outside the job's own group and
/// `hold` is set, those that it was found by stay, stopped.
fn kill(rest: &[Member], job: i32, hold: bool, deadline: Instant) -> Option<Process> {
    let living = || -> Vec<&Member> { rest.iter().filter(|m| lives(&m.process)).collect() };
    let end = |m: &Member| {
        if m.process.pid == m.process.group {
            signal_group(&m.process, job, libc::SIGKILL);
        }
        signal(&m.process, libc::SIGKILL);
    };
    loop {
        let left = living();
        // Those that others were found by.
        let by = |m: &&Member| {
            [m.by.map(|by| by.pid), Some(m.process.group)].map(|n| (n, m.process.pid))
        };
        let needed: BTreeSet<i32> = (left.iter().flat_map(by))
            .filter_map(|(by, pid)| by.filter(|by| *by != pid))
            .collect();
        let mut last = left.iter().filter(|m| !needed.contains(&m.process.pid));
        if left.is_empty() {
            return None;
        }
        let late = Instant::now() > deadline;
        let mut any = false;
        for m in last.clone().filter(|m| !m.refused) {
            end(m);
            any = true;
        }
        if any && !late {
            std::thread::sleep(POLL);
            continue;
        }
        if let Some(m) = last.find(|m| hold && m.process.group != job && lives(&m.process)) {
            return Some(m.process);
        }
        break;
    }
    // The job ends without what cannot be ended.
    for m in rest.iter().rev() {
        end(m);
    }
    loop {
        let left = living();
        if left.iter().all(|m| m.refused) || Instant::now() > deadline {
            return left.first().map(|m| m.process);
        }
        std::thread::sleep(POLL);
    }
}

/// End every process of a job but its first one, which stays, stopped, for the caller to end: as long as it is
/// there, the rest can be found, so whoever is cut off here can be followed by another try. Returns once
/// they are gone. `Some` is a process that cannot be ended. With `hold`, what it was found by stays as well if
/// it is not in the job's own group, so that another try finds it again.
///
/// `job` is the number of the job's process group. `is_job` is asked, with the live processes of that group,
/// whether it still is the job.
pub fn end_rest(
    job: i32,
    is_job: impl Fn(&[Process]) -> bool,
    hold: bool,
    deadline: Instant,
) -> io::Result<Option<Process>> {
    loop {
        let mut rest = stop(job, &is_job, deadline)?;
        rest.retain(|m| {
            let p = &m.process;
            p.pid != job && p.pid != own_pid() && lives(p)
        });
        if rest.is_empty() {
            return Ok(None);
        }
        if let Some(p) = kill(&rest, job, hold, deadline) {
            return Ok(Some(p));
        }
        if Instant::now() > deadline {
            return Ok(Some(rest[0].process));
        }
        // Once more, for what came to be while they were stopped.
    }
}

/// As long as it lives, this thread is not interrupted by the signals that end or stop a command from
/// outside, which would leave a job stopped for ever. They arrive afterwards.
pub struct Uninterrupted(libc::sigset_t);

impl Uninterrupted {
    #[allow(clippy::new_without_default)]
    pub fn new() -> Uninterrupted {
        // SAFETY: the sets are locals, and `sigemptyset` makes them valid.
        unsafe {
            let (mut block, mut before) = (std::mem::zeroed(), std::mem::zeroed());
            libc::sigemptyset(&mut block);
            libc::sigemptyset(&mut before);
            for signal in [
                libc::SIGHUP,
                libc::SIGINT,
                libc::SIGQUIT,
                libc::SIGTERM,
                libc::SIGTSTP,
            ] {
                libc::sigaddset(&mut block, signal);
            }
            libc::pthread_sigmask(libc::SIG_BLOCK, &block, &mut before);
            Uninterrupted(before)
        }
    }
}

impl Drop for Uninterrupted {
    fn drop(&mut self) {
        // SAFETY: the set is the one that the system gave.
        unsafe { libc::pthread_sigmask(libc::SIG_SETMASK, &self.0, std::ptr::null_mut()) };
    }
}

#[cfg(target_os = "macos")]
mod platform {
    use super::*;

    /// `struct kinfo_proc` of <sys/sysctl.h>, which `libc` does not have. Unlike `proc_pidinfo` it also tells
    /// of setuid programs and of zombies.
    type Info = [u32; 162];
    const SIZE: usize = std::mem::size_of::<Info>();

    fn process(info: &Info) -> Process {
        // <sys/proc.h>
        const SSTOP: u8 = 4;
        const SZOMB: u8 = 5;
        let start = u64::from(info[0]) | u64::from(info[1]) << 32;
        Process {
            // `p_pid`, `e_ppid`, `e_pgid`, then `p_starttime` in microseconds and `p_stat`.
            pid: info[10] as i32,
            parent: info[140] as i32,
            group: info[141] as i32,
            start: start * 1_000_000 + u64::from(info[2]),
            state: match info[9].to_ne_bytes()[0] {
                SZOMB => State::Ended,
                SSTOP => State::Stopped,
                _ => State::Runs,
            },
        }
    }

    fn ask(name: &mut [i32], to: &mut [Info]) -> io::Result<usize> {
        let mut size = std::mem::size_of_val(to);
        // SAFETY: the pointers are to slices of the given sizes.
        let r = unsafe {
            let (len, to) = (name.len() as u32, to.as_mut_ptr().cast());
            libc::sysctl(
                name.as_mut_ptr(),
                len,
                to,
                &mut size,
                std::ptr::null_mut(),
                0,
            )
        };
        if r == 0 {
            Ok(size / SIZE)
        } else {
            Err(io::Error::last_os_error())
        }
    }

    pub fn all() -> io::Result<Vec<Process>> {
        let mut name = [libc::CTL_KERN, libc::KERN_PROC, libc::KERN_PROC_ALL];
        let mut infos: Vec<Info> = vec![[0; 162]; 2048];
        loop {
            match ask(&mut name, &mut infos) {
                Ok(n) => return Ok(infos[..n].iter().map(process).collect()),
                Err(e) if e.raw_os_error() == Some(libc::ENOMEM) => {
                    infos = vec![[0; 162]; infos.len() * 2];
                }
                Err(e) => return Err(e),
            }
        }
    }

    /// `None` if there is no such process.
    pub fn look(pid: i32) -> Option<Process> {
        let mut name = [libc::CTL_KERN, libc::KERN_PROC, libc::KERN_PROC_PID, pid];
        let mut info = [[0; 162]; 1];
        let found = ask(&mut name, &mut info).ok()?;
        (found == 1).then(|| process(&info[0]))
    }
}

#[cfg(not(target_os = "macos"))]
mod platform {
    use super::*;
    use crate::jobs::fields;
    use std::fs;

    pub fn all() -> io::Result<Vec<Process>> {
        let mut all = vec![];
        for entry in fs::read_dir("/proc")? {
            let pid = entry?.file_name().to_str().and_then(|n| n.parse().ok());
            // One that has ended since is no error.
            all.extend(pid.and_then(look));
        }
        Ok(all)
    }

    /// `None` if there is no such process.
    pub fn look(pid: i32) -> Option<Process> {
        let stat = fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
        let fields = fields(&stat);
        Some(Process {
            state: state(pid, &fields)?,
            pid,
            parent: fields.get(1)?.parse().ok()?,
            group: fields.get(2)?.parse().ok()?,
            start: fields.get(19)?.parse().ok()?,
        })
    }

    fn of_thread(fields: &[&str]) -> Option<State> {
        Some(match *fields.first()? {
            "Z" | "X" => State::Ended,
            "T" | "t" => State::Stopped,
            "D" => State::Waits,
            _ => State::Runs,
        })
    }

    /// The state of a process, by the fields of its line in `/proc`. That line tells of its first thread, which
    /// can end before the others: then theirs count.
    pub fn state(pid: i32, line: &[&str]) -> Option<State> {
        let first = of_thread(line)?;
        let threads = line.get(17).and_then(|n| n.parse().ok()).unwrap_or(1);
        if first != State::Ended || threads < 2 {
            return Some(first);
        }
        let Ok(dir) = fs::read_dir(format!("/proc/{pid}/task")) else {
            return Some(first);
        };
        let stats = dir
            .flatten()
            .map(|e| fs::read_to_string(e.path().join("stat")));
        let states: Vec<State> = stats
            .filter_map(|stat| of_thread(&fields(&stat.ok()?)))
            .collect();
        let of_all = [State::Runs, State::Waits, State::Stopped];
        let found = of_all.into_iter().find(|s| states.contains(s));
        Some(found.unwrap_or(State::Ended))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::process::CommandExt;
    use std::process::{Child, Command};

    fn process(pid: i32, parent: i32, group: i32) -> Process {
        Process {
            pid,
            parent,
            group,
            start: 1,
            state: State::Runs,
        }
    }

    fn pids(all: &[Process], outside: &[i32]) -> Vec<i32> {
        let found = members(all, 100, |p| !outside.contains(&p.pid));
        found.iter().map(|(p, _)| p.pid).collect()
    }

    #[test]
    fn a_job_is_its_group_and_what_that_has_started() {
        let all = [
            process(104, 103, 102), // found only after its parent
            process(100, 50, 100),
            process(101, 100, 100),
            process(102, 101, 102), // `timeout`
            process(103, 102, 102),
            process(105, 1, 100), // its parent has ended
            process(106, 105, 106),
            process(107, 1, 102), // so has this one's, but `timeout` leads its group
        ];
        let mut found = pids(&all, &[]);
        let at = |pid| found.iter().position(|p| *p == pid).unwrap();
        assert!(at(102) < at(103) && at(103) < at(104));
        found.sort();
        assert_eq!(found, [100, 101, 102, 103, 104, 105, 106, 107]);
    }

    #[test]
    fn what_does_not_come_from_the_job_is_not_part_of_it() {
        let all = [
            process(1, 0, 1),
            process(50, 1, 50), // the daemon
            process(100, 50, 100),
            process(200, 50, 200), // the job beside it, also if this one has queued it
            process(201, 200, 201),
            process(110, 100, 110), // `setsid`, for example the daemon of another `QRUN_HOME`
            process(111, 110, 111), // a job of that daemon
            process(120, 1, 120),   // `set -m`, and what started it has ended
            process(131, 1, 130),   // the leader of its group is gone
        ];
        assert_eq!(pids(&all, &[110, 111]), [100]);
    }

    fn sleep() -> Child {
        let mut c = Command::new("sleep");
        c.arg("60").process_group(0).spawn().unwrap()
    }

    #[test]
    fn a_signal_goes_only_to_the_process_that_was_found() {
        let mut child = sleep();
        let found = look(child.id() as i32).unwrap();
        // The number belongs to another process now.
        let other = Process {
            start: found.start + 1,
            ..found
        };
        assert!(signal(&other, libc::SIGKILL));
        assert!(!confirmed(&other, None));
        std::thread::sleep(Duration::from_millis(100));
        let still = look(found.pid).unwrap();
        assert!(signal(&found, libc::SIGKILL));
        let deadline = Instant::now() + Duration::from_secs(10);
        while lives(&found) && Instant::now() < deadline {
            std::thread::sleep(POLL);
        }
        let ended = look(found.pid).map(|p| p.state);
        child.wait().unwrap();

        assert_ne!(still.state, State::Ended);
        assert_eq!(ended, Some(State::Ended));
        assert_eq!(look(found.pid), None);
        assert_eq!((found.parent, found.group), (own_pid(), found.pid));
        assert!(all().unwrap().iter().any(|p| p.pid == own_pid()));
    }

    /// Each process that is found has started the next one and is gone when it is looked at.
    #[test]
    fn a_chain_of_processes_is_ended_though_each_one_found_is_gone() {
        let marks = std::env::temp_dir().join(format!("qrun-chain-{}", own_pid()));
        let count = || std::fs::read(&marks).unwrap_or_default().len();
        let script = format!(
            "set -m; (c() {{ echo x >>'{}'; [ $SECONDS -lt 10 ] && c & }}; c; sleep 12) & wait; true",
            marks.display()
        );
        let mut job = Command::new("bash");
        let mut job = job.args(["-c", &script]).process_group(0).spawn().unwrap();
        let limit = Instant::now() + Duration::from_secs(10);
        while count() < 20 && Instant::now() < limit {
            std::thread::sleep(POLL);
        }
        let started = count();

        SLOW.set(Duration::from_millis(50));
        let deadline = Instant::now() + Duration::from_secs(3);
        let left = end_rest(job.id() as i32, |_| true, false, deadline);
        SLOW.set(Duration::ZERO);
        let before = count();
        std::thread::sleep(Duration::from_millis(300));
        let after = count();
        let _ = job.kill();
        job.wait().unwrap();
        let _ = std::fs::remove_file(&marks);

        assert!(started >= 20, "not started");
        assert_eq!((left.unwrap(), after), (None, before));
    }

    /// Run this in a new process with a process group of its own, which ends after it.
    #[cfg(not(target_os = "macos"))]
    fn forked(run: impl FnOnce()) -> i32 {
        // SAFETY: the new process makes only calls to the system, and ends without coming back.
        unsafe {
            let pid = libc::fork();
            assert!(pid >= 0);
            libc::setpgid(pid, 0);
            if pid == 0 {
                run();
                libc::_exit(0);
            }
            pid
        }
    }

    #[cfg(not(target_os = "macos"))]
    extern "C" fn pause(_: *mut libc::c_void) -> *mut libc::c_void {
        loop {
            // SAFETY: no preconditions.
            unsafe { libc::pause() };
        }
    }

    /// End a job of two processes after the state of one of them, picked by `which`, is `state`. Returns that
    /// one's state afterwards, and how long it took.
    #[cfg(not(target_os = "macos"))]
    fn end_two(job: i32, which: fn(&Process, i32) -> bool, state: State) -> (State, Duration) {
        let limit = Instant::now() + Duration::from_secs(10);
        let picked = loop {
            let all = all().unwrap();
            let two = all.iter().filter(|p| p.group == job).count() == 2;
            let found = all.iter().find(|p| which(p, job) && p.state == state);
            match found.filter(|_| two) {
                Some(p) => break *p,
                None => assert!(Instant::now() < limit, "not in that state"),
            }
            std::thread::sleep(POLL);
        };
        let begin = Instant::now();
        let left = end_rest(job, |_| true, false, begin + Duration::from_secs(3)).unwrap();
        let took = begin.elapsed();
        let after = again(&picked).map_or(State::Ended, |p| p.state);
        // SAFETY: the child has not been waited for, so the number is still its own.
        unsafe {
            libc::kill(job, libc::SIGKILL);
            libc::waitpid(job, std::ptr::null_mut(), 0);
        }
        assert_eq!(left, None);
        (after, took)
    }

    /// As dash and others start a program: the parent waits, in a way that no signal interrupts, until the child
    /// goes on. A stopped child does not.
    #[test]
    #[cfg(not(target_os = "macos"))]
    fn a_parent_in_vfork_does_not_hold_up_the_end() {
        let job = forked(|| {
            // SAFETY: without CLONE_VM the child has memory of its own, as after `fork`.
            let child = unsafe {
                let flags = libc::CLONE_VFORK | libc::SIGCHLD;
                libc::syscall(libc::SYS_clone, flags as libc::c_long, 0, 0, 0, 0)
            };
            if child == 0 {
                pause(std::ptr::null_mut());
            }
            pause(std::ptr::null_mut());
        });
        let (after, took) = end_two(job, |p, job| p.pid == job, State::Waits);
        assert!(
            after != State::Ended && took < Duration::from_secs(1),
            "{took:?}"
        );
    }

    #[test]
    #[cfg(not(target_os = "macos"))]
    fn a_process_whose_first_thread_has_ended_is_ended_too() {
        let job = forked(|| {
            // SAFETY: the thread uses nothing of this one, whose end leaves the process to it.
            unsafe {
                if libc::fork() == 0 {
                    let (mut thread, null) = (std::mem::zeroed(), std::ptr::null_mut());
                    libc::pthread_create(&mut thread, null, pause, null.cast());
                    libc::syscall(libc::SYS_exit, 0);
                }
            }
            pause(std::ptr::null_mut());
        });
        let threads = |p: &Process, job: i32| {
            p.parent == job && p.state != State::Ended && {
                let stat = std::fs::read_to_string(format!("/proc/{}/stat", p.pid));
                stat.is_ok_and(|s| s.contains(") Z "))
            }
        };
        let (after, _) = end_two(job, threads, State::Runs);
        assert_eq!(after, State::Ended);
    }

    #[test]
    fn signals_are_held_back_only_as_long_as_asked_for() {
        let held = || {
            // SAFETY: the set is a local, and nothing is changed.
            unsafe {
                let mut now = std::mem::zeroed();
                libc::pthread_sigmask(libc::SIG_BLOCK, std::ptr::null(), &mut now);
                [libc::SIGINT, libc::SIGTERM, libc::SIGTSTP]
                    .map(|s| libc::sigismember(&now, s) == 1)
            }
        };
        let before = held();
        let whole = Uninterrupted::new();
        assert_eq!(held(), [true; 3]);
        drop(whole);
        assert_eq!((before, held()), ([false; 3], [false; 3]));
    }

    #[test]
    fn nothing_is_ended_in_a_group_that_is_not_the_job() {
        let mut child = sleep();
        let pid = child.id() as i32;
        let deadline = Instant::now() + Duration::from_secs(3);
        let left = end_rest(pid, |_| false, false, deadline).unwrap();
        let state = look(pid).map(|p| p.state);
        // It is the first process of its group, and that is left to the caller, stopped.
        let rest = end_rest(pid, |g| g[0].pid == pid, false, deadline).unwrap();
        let after = look(pid).map(|p| p.state);
        child.kill().unwrap();
        child.wait().unwrap();

        assert_eq!((left, state), (None, Some(State::Runs)));
        assert_eq!((rest, after), (None, Some(State::Stopped)));
    }
}
