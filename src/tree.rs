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
//! process that leads it, and so keeps its number, is still the one that was found, and only if the group is in
//! the session of the job. What was stopped is ended, also if a look fails or the time is up.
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
    /// Linux: it lives, but the system shows nothing else of it (`hidepid`). Only `hidden` finds such a one.
    Hidden,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Process {
    pub pid: i32,
    pub parent: i32,
    pub group: i32,
    /// Tells it from others that have had its number: on Linux when it was started, on macOS a number that the system
    /// gives only once.
    pub start: u64,
    pub state: State,
}

/// A process of a job, as `stop` found it.
#[derive(Clone, Copy, Debug)]
struct Member {
    process: Process,
    /// The process that it was found by, or `None` for one of the job's own group, and for one of a stopped group
    /// whose leader is gone.
    by: Option<Process>,
    /// The system does not let us send it a signal.
    refused: bool,
}

#[cfg(not(target_os = "macos"))]
pub use platform::state;
pub use platform::{all, in_time, look};
#[cfg(target_os = "macos")]
pub use platform::{pids, started};

#[cfg(test)]
thread_local! {
    /// A process that acts as if it were another user's, and leads a process group.
    pub static REFUSES: std::cell::Cell<i32> = const { std::cell::Cell::new(0) };
    /// A process that `jobs` takes for one that is ending, for as long as it lives.
    pub static HANGS: std::cell::Cell<i32> = const { std::cell::Cell::new(0) };
    /// Linux: a process that acts as if `/proc` hid it.
    pub static HIDES: std::cell::Cell<i32> = const { std::cell::Cell::new(0) };
    /// How long it takes from the list of the processes to the first look at one of them.
    static SLOW: std::cell::Cell<Duration> = const { std::cell::Cell::new(Duration::ZERO) };
    /// In so many lists, what launchd has inherited is gone when it is looked at.
    #[cfg(target_os = "macos")]
    static STALE: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

fn own_pid() -> i32 {
    // SAFETY: no preconditions.
    unsafe { libc::getpid() }
}

fn session(pid: i32) -> Option<i32> {
    // SAFETY: no pointers.
    Some(unsafe { libc::getsid(pid) }).filter(|s| *s >= 0)
}

/// The session of a process group, by one of these processes of it that is still in it. A group lies in one
/// session, and macOS does not tell that of a process that has ended.
fn session_of(group: &[Process]) -> Option<i32> {
    group.iter().find_map(|p| {
        let session = session(p.pid);
        again(p).filter(|now| now.group == p.group)?;
        session
    })
}

/// The session of the group that this process leads, which can have ended. `None` if nobody can tell now.
fn session_led_by(leader: &Process) -> Option<i32> {
    let mut found = session_of(&[*leader]);
    for _ in 0..10 {
        // In a group whose processes start the next one and end, all of them can be gone when they are asked.
        found = found.or_else(|| session_of(&platform::group(leader.group)));
    }
    found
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
    let p = *p;
    if p.pid <= 1 || p.pid == own_pid() || !lives(&p) {
        return true;
    }
    #[cfg(test)]
    if REFUSES.get() == p.pid {
        return false;
    }
    let sent = in_time(move || {
        // SAFETY: no pointers, and the number is that of one process.
        let r = if lives(&p) {
            unsafe { libc::kill(p.pid, signal) }
        } else {
            0
        };
        r == 0 || io::Error::last_os_error().raw_os_error() != Some(libc::EPERM)
    });
    // It gets the signal before it does anything.
    sent.unwrap_or(true)
}

/// Send a signal to the whole process group that this process leads, also to those in it that no list has shown:
/// one that starts the next and ends, over and over, can be gone each time it is looked at. Not to the
/// group of the job, whose first process has to outlive what is found through it: `kill` ends that one only on macOS, and
/// only together with what launchd has inherited. And not to our own. Returns whether it was sent.
fn signal_group(leader: &Process, job: i32, signal: i32) -> bool {
    let group = leader.pid;
    // SAFETY: no preconditions.
    let own = unsafe { libc::getpgrp() };
    if group <= 1 || group == job || group == own {
        return false;
    }
    #[cfg(test)]
    if REFUSES.get() == group {
        return false;
    }
    let leader = *leader;
    let sent = in_time(move || {
        // Also if it has ended: it keeps the number until its parent has read the exit code.
        let same = again(&leader).is_some_and(|now| now.group == group);
        // SAFETY: no pointers, and the number is that of one process group.
        same && unsafe { libc::kill(-group, signal) } == 0
    });
    sent.unwrap_or(true)
}

/// The processes in `all` that belong to the job with the process group `job`, each one after the one it was
/// found by, which is `None` for those of the job's own group. `halted` are the leaders of the groups that were
/// stopped as a whole: what is in these belongs to it also if the leader has been collected since. `inside` says
/// whether a process is in the session of the job.
fn members(
    all: &[Process],
    job: Option<i32>,
    halted: &[Process],
    inside: impl Fn(&Process) -> bool,
) -> Vec<(Process, Option<Process>)> {
    // The number of a group is given to a new process only once nothing is left in the group.
    let again = |l: &Process| all.iter().any(|p| p.pid == l.pid && p.start != l.start);
    let halted: BTreeSet<i32> = (halted.iter().filter(|l| !again(l)))
        .map(|l| l.group)
        .collect();
    let mut found: BTreeMap<i32, Process> = BTreeMap::new();
    let mut members = vec![];
    loop {
        let before = members.len();
        for p in all {
            let leader = || found.get(&p.group).filter(|l| l.pid == l.group);
            let by = match found.get(&p.parent).or_else(leader) {
                _ if found.contains_key(&p.pid) => continue,
                _ if Some(p.group) == job => None,
                None if !halted.contains(&p.group) => continue,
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
/// after the one that it was found by. Whatever gets a signal here is among them, unless the list of the processes
/// cannot be read any more until the deadline.
fn stop(
    job: i32,
    is_job: &dyn Fn(&[Process]) -> bool,
    deadline: Instant,
) -> io::Result<Vec<Member>> {
    let mut stopped: Vec<Member> = vec![];
    // The leaders of the groups that got the signal as a whole.
    let mut halted: Vec<Process> = vec![];
    // Those of groups in another session.
    let mut detached: Vec<Process> = vec![];
    let mut of_job = None;
    loop {
        // Before the list is made: one that still ran then may have started another one unseen.
        let runs = |m: &Member| {
            let now = again(&m.process).filter(|p| !m.refused && p.pid != own_pid());
            now.is_some_and(|now| now.state == State::Runs)
        };
        let calm = !stopped.iter().any(runs);
        let late = Instant::now() > deadline;
        let all = match all() {
            Err(e) if stopped.is_empty() => return Err(e),
            // What has been stopped must not stay so.
            Err(_) if late => return Ok(stopped),
            Err(_) => {
                std::thread::sleep(POLL);
                continue;
            }
            Ok(all) => all,
        };
        #[cfg(test)]
        std::thread::sleep(SLOW.get());
        let group = all.iter().filter(|p| p.group == job).copied();
        let group: Vec<Process> = group.filter(|p| p.state != State::Ended).collect();
        let there = !group.is_empty() && is_job(&group);
        // Without the job, there is still what was stopped with its group and has not been seen.
        if !there && halted.is_empty() {
            return Ok(stopped);
        }
        of_job = of_job.or_else(|| session_of(&group));
        let Some(of_job) = of_job else {
            // All of these are gone, but they may have started others.
            if late {
                return Ok(stopped);
            }
            std::thread::sleep(POLL);
            continue;
        };
        let inside = |p: &Process| match session(p.pid) {
            Some(session) => session == of_job,
            // macOS does not tell. It gets no signal, and its group only after `session_led_by`.
            None => p.state == State::Ended,
        };
        let members = members(&all, there.then_some(job), &halted, inside);
        let mut new = false;
        let mut groups = BTreeSet::new();
        for (p, by) in &members {
            let known = |m: &Member| (m.process.pid, m.process.start) == (p.pid, p.start);
            if stopped.iter().any(known) {
                // Something has let it go on.
                if p.state == State::Runs {
                    signal(p, libc::SIGSTOP);
                }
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
        // One that has ended between the list and the look at it is not in `all`, and may have started another one. So
        // nothing may be in the groups by now but what was calm before.
        let known = |pid: &i32| {
            let mut same = stopped.iter().filter(|m| m.process.pid == *pid);
            same.any(|m| again(&m.process).is_some())
        };
        if calm && !new {
            let leaders = members.iter().map(|(p, _)| p).chain(&halted);
            for l in leaders.filter(|l| l.pid == l.group && l.group != job) {
                let ours = !detached
                    .iter()
                    .any(|d| (d.pid, d.start) == (l.pid, l.start));
                if ours && !platform::numbers(l.group).iter().all(known) {
                    groups.insert(l.group);
                }
            }
        }
        if calm && !new && groups.is_empty() || late {
            return Ok(stopped);
        }
        // Only if another look follows, which finds all that this stops.
        for (p, by) in &members {
            let leads = p.pid == p.group && groups.contains(&p.group);
            if !leads || !confirmed(p, by.as_ref()) {
                continue;
            }
            match session_led_by(p) {
                Some(session) if session != of_job => detached.push(*p),
                Some(_) if signal_group(p, job, libc::SIGSTOP) => halted.push(*p),
                _ => (),
            }
        }
        if !new {
            std::thread::sleep(POLL);
        }
    }
}

/// Whether another try finds this one again, by the same way as this one did.
fn findable(m: &Member, rest: &[Member], job: i32) -> bool {
    let Some(by) = m.by else {
        return m.process.group == job;
    };
    let found = rest.iter().find(|m| m.process.pid == by.pid);
    again(&by).is_some() && found.is_none_or(|m| findable(m, rest, job))
}

/// Kill the stopped processes, each one once those that were found by it are gone, so that these can be found
/// again as long as they live. Returns one that cannot be ended. If it is outside the job's own group and
/// `hold` is set, those that it was found by stay, stopped. `rest` also has those that have ended: others may
/// have been found by them, and they are there only until their parent goes on or ends.
///
/// When a process ends that launchd has inherited, macOS can send SIGHUP and SIGCONT to its group if something in it is
/// stopped, and that would go on. So a process is ended before its parent, and those that launchd has are killed together
/// with the leader of their group. `first` is the leader of the job's own group, which is not in `rest`.
fn kill(
    rest: &[Member],
    first: Option<&Process>,
    job: i32,
    hold: bool,
    deadline: Instant,
) -> Option<Process> {
    let living = || -> Vec<&Member> { rest.iter().filter(|m| lives(&m.process)).collect() };
    let end = |m: &Member| {
        if m.process.pid == m.process.group {
            signal_group(&m.process, job, libc::SIGKILL);
        }
        signal(&m.process, libc::SIGKILL);
    };
    // The leaders first: nothing in their groups can go on then.
    let end_together = |these: &[&Member]| {
        for m in these.iter().filter(|_| cfg!(target_os = "macos")) {
            let leads = |l: &&Member| l.process.pid == m.process.group && lives(&l.process);
            match first.filter(|l| l.pid == m.process.group) {
                Some(first) => _ = signal(first, libc::SIGKILL),
                None => rest.iter().find(leads).into_iter().for_each(end),
            }
        }
        these.iter().for_each(|m| end(m));
    };
    loop {
        let left = living();
        // Those that others were found by, and their parents: launchd inherits what a parent leaves.
        let by = |m: &&Member| {
            let p = &m.process;
            [m.by.map(|by| by.pid), Some(p.group), Some(p.parent)].map(|n| (n, p.pid))
        };
        let mut needed: BTreeSet<i32> = (left.iter().flat_map(by))
            .filter_map(|(by, pid)| by.filter(|by| *by != pid))
            .collect();
        for m in rest.iter().rev() {
            if let Some(by) = m.by.filter(|_| needed.contains(&m.process.pid)) {
                needed.insert(by.pid);
            }
        }
        let of_launchd = |m: &&Member| {
            let now = again(&m.process).filter(|_| cfg!(target_os = "macos") && !m.refused);
            now.is_some_and(|now| now.parent == 1)
        };
        let last = left.iter().filter(|m| !needed.contains(&m.process.pid));
        let (inherited, last): (Vec<&Member>, Vec<&Member>) = last.partition(|m| of_launchd(m));
        if left.is_empty() {
            return None;
        }
        let late = Instant::now() > deadline;
        let mut any = false;
        for m in last.iter().filter(|m| !m.refused) {
            end(m);
            any = true;
        }
        if last.is_empty() && !inherited.is_empty() {
            end_together(&inherited);
            any = true;
        }
        if any && !late {
            std::thread::sleep(POLL);
            continue;
        }
        let stays = |m: &&&Member| hold && m.process.group != job && lives(&m.process);
        if let Some(m) = last.iter().find(stays) {
            for lost in left.iter().filter(|m| !findable(m, rest, job)) {
                end(lost);
            }
            return Some(m.process);
        }
        break;
    }
    // The job ends without what cannot be ended. Not the group of a leader that has ended: on macOS that can be one
    // that is detached, and what belongs to the job in such a group is in `rest` itself.
    let left: Vec<&Member> = rest.iter().rev().filter(|m| lives(&m.process)).collect();
    end_together(&left);
    loop {
        let left = living();
        if left.iter().all(|m| m.refused) || Instant::now() > deadline {
            return left.first().map(|m| m.process);
        }
        std::thread::sleep(POLL);
    }
}

/// A process outside the job's own group that one of these stopped ones has started, and that the system hides. What is
/// in its group cannot be listed, nor found again without the one that has started it.
fn hidden_outside(stopped: &[Member], job: i32) -> Option<Process> {
    let mut hidden = (stopped.iter()).flat_map(|m| platform::hidden(&m.process));
    hidden.find(|p| p.group != job && session(p.pid) == session(p.parent))
}

/// End every process of a job but its first one, which stays, stopped, for the caller to end: as long as it is
/// there, the rest can be found, so whoever is cut off here can be followed by another try. On macOS it is ended here
/// as well if launchd has inherited a process of the job's own group (see `kill`). Returns once
/// they are gone. `Some` is a process that cannot be ended. With `hold`, what it was found by stays as well if
/// it is not in the job's own group, and so does all of that group, so that another try finds it again. If that one is
/// hidden, all of the job stays, stopped.
///
/// What is outside the job's own group is ended before anything in it: the first process may end with the group, and
/// then the next job can start.
///
/// `job` is the number of the job's process group. `is_job` is asked, with the live processes of that group,
/// whether it still is the job.
pub fn end_rest(
    job: i32,
    is_job: impl Fn(&[Process]) -> bool,
    hold: bool,
    deadline: Instant,
) -> io::Result<Option<Process>> {
    // What an earlier look has found of the job's own group, and stopped.
    let mut found: Vec<Member> = vec![];
    loop {
        let mut rest = match stop(job, &is_job, deadline) {
            Err(e) if found.is_empty() => return Err(e),
            rest => rest.unwrap_or_default(),
        };
        // If something else has ended the first process meanwhile, this look may not show the rest any more.
        let seen: BTreeSet<i32> = rest.iter().map(|m| m.process.pid).collect();
        rest.extend(found.drain(..).filter(|m| !seen.contains(&m.process.pid)));
        if let Some(p) = hold.then(|| hidden_outside(&rest, job)).flatten() {
            return Ok(Some(p));
        }
        let first = rest.iter().map(|m| m.process).find(|p| p.pid == job);
        rest.retain(|m| {
            let p = &m.process;
            p.pid != job && p.pid != own_pid()
        });
        let Some(one) = rest.iter().map(|m| m.process).find(lives) else {
            return Ok(None);
        };
        let (own, outside): (Vec<Member>, Vec<Member>) =
            rest.into_iter().partition(|m| m.process.group == job);
        let any_outside = outside.iter().any(|m| lives(&m.process));
        let stays = kill(&outside, None, job, hold, deadline);
        if hold && stays.is_some() {
            return Ok(stays);
        }
        let late = Instant::now() > deadline;
        if !any_outside || stays.is_some() || late {
            let of_group = kill(&own, first.as_ref(), job, hold, deadline);
            if let Some(p) = stays.or(of_group) {
                return Ok(Some(p));
            }
            if late {
                return Ok(Some(one));
            }
        } else {
            found = own;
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

    /// `struct kinfo_proc` of <sys/sysctl.h>, which `libc` does not have.
    type Info = [u32; 162];

    /// What `sysctl` says of a process, or `None` if there is none with this number. For this it waits until the process
    /// has started, which can take minutes, and in the list of all processes for each of them. So it is asked only for
    /// what `proc_pidinfo` does not tell, about one process, and not for longer than this.
    /// ([decision](../docs/decisions/2026-12-29-the-list-of-processes-on-macos-waits-for-none-of-them.md)).
    fn ask(pid: i32) -> Option<Info> {
        limited(Duration::from_secs(1), move || {
            let mut name = [libc::CTL_KERN, libc::KERN_PROC, libc::KERN_PROC_PID, pid];
            let mut info: Info = [0; 162];
            let mut size = std::mem::size_of::<Info>();
            // SAFETY: the pointers are to locals of the given sizes.
            let r = unsafe {
                let (len, to) = (name.len() as u32, info.as_mut_ptr().cast());
                let none = std::ptr::null_mut();
                libc::sysctl(name.as_mut_ptr(), len, to, &mut size, none, 0)
            };
            (r == 0 && size == std::mem::size_of::<Info>()).then_some(info)
        })
        .flatten()
    }

    /// To send a signal: for a process that is in the middle of its start, macOS comes back from that only once the start
    /// is over, and it gets the signal then. `None` if it is not over after a moment. What has to be true for the signal is
    /// to be looked at in `run`, right before it.
    pub fn in_time<T, F>(run: F) -> Option<T>
    where
        T: Send + 'static,
        F: FnOnce() -> T + Clone + Send + 'static,
    {
        limited(Duration::from_millis(100), run)
    }

    /// What this returns, or `None` if it takes longer. It then goes on in a thread of its own. If the system has no thread
    /// left, it is waited for: a signal has to be sent all the same.
    pub(super) fn limited<T, F>(limit: Duration, run: F) -> Option<T>
    where
        T: Send + 'static,
        F: FnOnce() -> T + Clone + Send + 'static,
    {
        let (to, from) = std::sync::mpsc::channel();
        let here = run.clone();
        match std::thread::Builder::new().spawn(move || _ = to.send(run())) {
            Ok(_) => from.recv_timeout(limit).ok(),
            Err(_) => Some(here()),
        }
    }

    /// `p_starttime`, in microseconds.
    fn start(info: &Info) -> u64 {
        let seconds = u64::from(info[0]) | u64::from(info[1]) << 32;
        seconds * 1_000_000 + u64::from(info[2])
    }

    /// When a process was started, in seconds, also one of another user, of which `proc_pidinfo` does not tell it.
    pub fn started(pid: i32) -> Option<u64> {
        ask(pid).map(|info| start(&info) / 1_000_000)
    }

    fn state(pid: i32, stat: u32) -> State {
        // <sys/proc.h>
        match stat {
            4 if is_busy(pid) => State::Runs,
            4 => State::Stopped,
            5 => State::Ended,
            _ => State::Runs,
        }
    }

    /// Whether a stopped process is still in a call to the system. macOS shows it as stopped at once, but it comes to a halt
    /// only when it leaves the call. If that is `fork`, the new process is there after that, and nothing has stopped it.
    /// Then a thread runs, or waits in a way that a signal does not interrupt. If the system does not tell, it is not.
    fn is_busy(pid: i32) -> bool {
        // <sys/proc_info.h>
        const PROC_PIDLISTTHREADS: i32 = 6;
        let mut threads = vec![0u64; 64];
        let got = loop {
            let size = std::mem::size_of_val(&threads[..]) as i32;
            // SAFETY: the buffer has the given size.
            let got = unsafe {
                let to = threads.as_mut_ptr().cast();
                libc::proc_pidinfo(pid, PROC_PIDLISTTHREADS, 0, to, size)
            };
            if got < size {
                break got.max(0) as usize / std::mem::size_of::<u64>();
            }
            threads = vec![0; threads.len() * 2];
        };
        threads[..got].iter().any(|thread| {
            // SAFETY: the struct is plain numbers, and has the given size.
            let (found, size, info) = unsafe {
                let mut info: libc::proc_threadinfo = std::mem::zeroed();
                let size = std::mem::size_of_val(&info) as i32;
                let to = (&raw mut info).cast();
                let flavor = libc::PROC_PIDTHREADINFO;
                (
                    libc::proc_pidinfo(pid, flavor, *thread, to, size),
                    size,
                    info,
                )
            };
            let busy = [libc::TH_STATE_RUNNING, libc::TH_STATE_UNINTERRUPTIBLE];
            found == size && busy.contains(&info.pth_run_state)
        })
    }

    /// Fill `to` by `proc_pidinfo`, for a process that is ending or a zombie as well.
    fn info<T>(pid: i32, flavor: i32, to: &mut T) -> io::Result<()> {
        let size = std::mem::size_of::<T>() as i32;
        // SAFETY: `to` has the given size, and is plain numbers.
        let got = unsafe { libc::proc_pidinfo(pid, flavor, 1, (&raw mut *to).cast(), size) };
        if got == size {
            return Ok(());
        }
        Err(io::Error::last_os_error())
    }

    /// The number that the system gives a process for life, and to no other one before a restart of the machine.
    fn unique(pid: i32) -> io::Result<u64> {
        // `struct proc_uniqidentifierinfo` of <sys/proc_info.h> in the kernel's sources; not in the SDK.
        const PROC_PIDUNIQIDENTIFIERINFO: i32 = 17;
        let mut ids = [0u64; 7];
        info(pid, PROC_PIDUNIQIDENTIFIERINFO, &mut ids)?;
        Ok(ids[2])
    }

    fn read(pid: i32) -> io::Result<Process> {
        loop {
            let start = unique(pid)?;
            // SAFETY: the struct is plain numbers.
            let mut found: libc::proc_bsdshortinfo = unsafe { std::mem::zeroed() };
            info(pid, libc::PROC_PIDT_SHORTBSDINFO, &mut found)?;
            // Otherwise the number has changed hands in between.
            if unique(pid)? == start {
                return Ok(Process {
                    pid,
                    parent: found.pbsi_ppid as i32,
                    group: found.pbsi_pgid as i32,
                    start,
                    state: state(pid, found.pbsi_status),
                });
            }
        }
    }

    /// `None` if there is no such process.
    pub fn look(pid: i32) -> Option<Process> {
        match read(pid) {
            Ok(found) => Some(found),
            Err(e) if e.raw_os_error() == Some(libc::ESRCH) => None,
            // Something keeps us from asking. It is not to be missed for that.
            Err(_) => ask(pid).map(|info| Process {
                // `e_ppid`, `e_pgid` and `p_stat`.
                pid,
                parent: info[140] as i32,
                group: info[141] as i32,
                start: start(&info),
                state: state(pid, info[9] & 0xff),
            }),
        }
    }

    /// The numbers of all processes, or of those of one process group, zombies included. None if they cannot be read.
    pub fn pids(group: Option<i32>) -> Vec<i32> {
        // <sys/proc_info.h>
        const PROC_ALL_PIDS: u32 = 1;
        const PROC_PGRP_ONLY: u32 = 2;
        let (which, of) = group.map_or((PROC_ALL_PIDS, 0), |g| (PROC_PGRP_ONLY, g as u32));
        let mut pids = vec![0i32; 4096];
        loop {
            let size = std::mem::size_of_val(&pids[..]) as i32;
            // SAFETY: the buffer has the given size.
            let got = unsafe { libc::proc_listpids(which, of, pids.as_mut_ptr().cast(), size) };
            if got < size {
                pids.truncate(got.max(0) as usize / std::mem::size_of::<i32>());
                pids.retain(|p| *p > 0);
                return pids;
            }
            pids = vec![0; pids.len() * 2];
        }
    }

    pub fn all() -> io::Result<Vec<Process>> {
        for _ in 0..10 {
            if let Some(pids) = whole(pids(None)) {
                let mut all = look_at(pids);
                let known: BTreeSet<i32> = all.iter().map(|p| p.pid).collect();
                let groups: BTreeSet<i32> = all.iter().map(|p| p.group).collect();
                // Zombies come last in the list, so some can be missing. What they led is found by them.
                all.extend(groups.difference(&known).filter_map(|g| look(*g)));
                return Ok(all);
            }
        }
        Err(io::Error::other("the processes cannot be listed"))
    }

    /// The system makes room for 20 processes more than there are, and leaves out the oldest ones if even more have come
    /// before it goes through them. The oldest is launchd.
    pub(super) fn whole(pids: Vec<i32>) -> Option<Vec<i32>> {
        pids.contains(&1).then_some(pids)
    }

    /// The processes of a group, or none if they cannot be read.
    pub fn group(group: i32) -> Vec<Process> {
        look_at(pids(Some(group)))
    }

    fn look_at(pids: Vec<i32>) -> Vec<Process> {
        #[cfg(test)]
        if STALE.get() > 0 {
            STALE.set(STALE.get() - 1);
            std::thread::sleep(Duration::from_millis(50));
            // On a busy machine one can still be there. By now launchd has inherited it.
            let there = |p: &Process| p.parent != 1 || p.state == State::Ended;
            return pids.into_iter().filter_map(look).filter(there).collect();
        }
        pids.into_iter().filter_map(look).collect()
    }

    /// The numbers of all that is in this group at one moment: the system does not let a process start or end while it
    /// makes this list.
    pub fn numbers(group: i32) -> Vec<i32> {
        pids(Some(group))
    }

    /// Nothing is hidden here.
    pub fn hidden(_: &Process) -> Vec<Process> {
        vec![]
    }
}

#[cfg(not(target_os = "macos"))]
mod platform {
    use super::*;
    use crate::jobs::fields;
    use std::fs;
    use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};

    /// To send a signal, which nothing holds up here.
    pub fn in_time<T>(run: impl FnOnce() -> T) -> Option<T> {
        Some(run())
    }

    pub fn all() -> io::Result<Vec<Process>> {
        let mut all = vec![];
        for entry in fs::read_dir("/proc")? {
            let pid = entry?.file_name().to_str().and_then(|n| n.parse().ok());
            // One that has ended since is no error.
            all.extend(pid.and_then(look));
        }
        Ok(all)
    }

    /// Not needed here: the leader of a group tells its session also after it has ended.
    pub fn group(_: i32) -> Vec<Process> {
        vec![]
    }

    /// Not needed here: a signal to a group reaches all of it. `fork` begins again if one has come meanwhile.
    pub fn numbers(_: i32) -> Vec<i32> {
        vec![]
    }

    /// `None` if there is no such process, or `/proc` hides it.
    pub fn look(pid: i32) -> Option<Process> {
        #[cfg(test)]
        if HIDES.get() == pid {
            return None;
        }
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

    /// What this stopped process has started and `/proc` hides, as it does with `hidepid` for what runs as another user.
    /// The kernel names the children of a process also then. Without those of which only the exit code is left.
    pub fn hidden(parent: &Process) -> Vec<Process> {
        let threads = fs::read_dir(format!("/proc/{}/task", parent.pid));
        let lists = (threads.into_iter().flatten().flatten())
            .filter_map(|t| fs::read_to_string(t.path().join("children")).ok());
        let pids: Vec<i32> = lists
            .flat_map(|l| {
                l.split(' ')
                    .filter_map(|n| n.parse().ok())
                    .collect::<Vec<_>>()
            })
            .collect();
        let hidden = pids.into_iter().filter(|p| look(*p).is_none() && runs(*p));
        let process = |pid| Process {
            pid,
            parent: parent.pid,
            // SAFETY: no pointers.
            group: unsafe { libc::getpgid(pid) },
            start: 0,
            state: State::Hidden,
        };
        hidden.map(process).filter(|p| p.group > 1).collect()
    }

    /// Whether a process has not ended, also if `/proc` hides it. Before Linux 5.3 nobody can tell, and the answer is no.
    fn runs(pid: i32) -> bool {
        // SAFETY: no pointers.
        let fd = unsafe { libc::syscall(libc::SYS_pidfd_open, pid, 0) } as i32;
        if fd < 0 {
            return false;
        }
        // SAFETY: the descriptor is new, so nobody else closes it.
        let fd = unsafe { OwnedFd::from_raw_fd(fd) };
        let mut ask = libc::pollfd {
            fd: fd.as_raw_fd(),
            events: libc::POLLIN,
            revents: 0,
        };
        // It can be read once the process has ended.
        // SAFETY: the pointer is to a local, and that is one entry.
        unsafe { libc::poll(&mut ask, 1, 0) == 0 }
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
        let found = members(all, Some(100), &[], |p| !outside.contains(&p.pid));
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

    #[test]
    fn what_is_left_of_a_stopped_group_is_found_without_its_leader() {
        let all = [
            process(100, 50, 100),
            process(131, 1, 130), // the leader has been collected
            process(132, 131, 132),
            process(141, 1, 140), // this one too, and its number was given out again
            process(140, 1, 140),
        ];
        let leaders = [process(130, 100, 130), process(140, 100, 140)];
        let mut again = all;
        again[4].start = 2;
        // Also when the job itself has ended.
        for job in [Some(100), None] {
            let found = members(&again, job, &leaders, |_| true);
            let found: Vec<i32> = found.iter().map(|(p, _)| p.pid).collect();
            let first = job.into_iter().collect::<Vec<i32>>();
            assert_eq!(found, [first, vec![131, 132]].concat());
        }
    }

    /// A process that is not waited for, once it has ended. It leaves another one in its process group.
    fn ended_leader(c: &mut Command) -> (Child, Process) {
        let child = c.args(["-c", "sleep 60 & exit 0"]).spawn().unwrap();
        let limit = Instant::now() + Duration::from_secs(10);
        loop {
            match look(child.id() as i32) {
                Some(p) if p.state == State::Ended => return (child, p),
                _ => assert!(Instant::now() < limit, "it has not ended"),
            }
            std::thread::sleep(POLL);
        }
    }

    #[test]
    fn the_session_of_a_group_is_known_also_if_its_leader_has_ended() {
        let here = session(own_pid()).unwrap();
        let mut detached = Command::new("sh");
        // SAFETY: only a call to the system.
        unsafe {
            detached.pre_exec(|| {
                libc::setsid();
                Ok(())
            })
        };
        let of = [Command::new("sh").process_group(0), &mut detached].map(|c| {
            let (mut child, leader) = ended_leader(c);
            let found = session_led_by(&leader);
            // SAFETY: the leader has not been waited for, so the number is that of its group.
            unsafe { libc::kill(-leader.group, libc::SIGKILL) };
            child.wait().unwrap();
            (found, leader.pid)
        });
        assert_eq!(of.map(|(found, _)| found), [Some(here), Some(of[1].1)]);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn a_call_that_does_not_come_back_is_not_waited_for() {
        let never = || std::thread::sleep(Duration::from_secs(3600));
        assert_eq!(platform::limited(Duration::from_millis(10), never), None);
        assert_eq!(platform::limited(Duration::from_secs(60), || 5), Some(5));
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn a_list_of_processes_that_was_cut_short_is_not_used() {
        assert_eq!(platform::whole(vec![7, 5]), None);
        assert_eq!(platform::whole(vec![7, 5, 1]), Some(vec![7, 5, 1]));
        assert!(platform::whole(platform::pids(None)).is_some());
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

    /// As above, and nobody can stop the group before the list is made again: its leader has ended, and whatever is listed
    /// is gone when it is asked for its session.
    #[cfg(target_os = "macos")]
    #[test]
    fn a_chain_of_processes_is_ended_though_no_look_shows_one_of_them() {
        let marks = std::env::temp_dir().join(format!("qrun-unseen-{}", own_pid()));
        let count = || std::fs::read(&marks).unwrap_or_default().len();
        let script = format!(
            "set -m; (c() {{ echo x >>'{}'; [ $SECONDS -lt 40 ] && c & }}; c
             while ps -o command= -p $$ | grep -q bash; do sleep 0.05; done) & exec sleep 60",
            marks.display()
        );
        // The leader ends once the job has become a program that does not ask for its exit code.
        let mut job = Command::new("bash");
        let mut job = job.args(["-c", &script]).process_group(0).spawn().unwrap();
        let pid = job.id() as i32;
        let leader = || {
            let ended = |p: &Process| p.parent == pid && p.pid == p.group;
            let all = all().unwrap();
            all.into_iter()
                .find(|p| ended(p) && p.state == State::Ended)
        };
        let limit = Instant::now() + Duration::from_secs(10);
        while (count() < 20 || leader().is_none()) && Instant::now() < limit {
            std::thread::sleep(POLL);
        }
        let (started, leader) = (count(), leader());

        // The first list, ten looks for the session, and the second list.
        STALE.set(12);
        let deadline = Instant::now() + Duration::from_secs(20);
        let left = end_rest(pid, |_| true, false, deadline);
        STALE.set(0);
        let before = count();
        std::thread::sleep(Duration::from_millis(300));
        let after = count();
        if let Some(leader) = leader {
            for _ in 0..100 {
                // SAFETY: the leader has not been waited for, so the number is that of its group.
                unsafe { libc::kill(-leader.group, libc::SIGKILL) };
                std::thread::sleep(POLL);
            }
        }
        let _ = job.kill();
        job.wait().unwrap();
        let _ = std::fs::remove_file(&marks);

        assert!(started >= 20 && leader.is_some(), "not started");
        assert_eq!((left.unwrap(), after), (None, before));
    }

    /// macOS shows a process as stopped at once, also in the middle of `fork`.
    #[cfg(target_os = "macos")]
    #[test]
    fn a_process_that_counts_as_stopped_starts_nothing_more() {
        let late = (0..60).filter(|_| {
            // SAFETY: the new processes make only calls to the system, and end without coming back.
            let pid = unsafe {
                let pid = libc::fork();
                assert!(pid >= 0);
                libc::setpgid(pid, 0);
                if pid == 0 {
                    for _ in 0..300 {
                        if libc::fork() == 0 {
                            libc::_exit(0);
                        }
                    }
                    libc::alarm(60);
                    libc::pause();
                    libc::_exit(0);
                }
                pid
            };
            std::thread::sleep(Duration::from_millis(4));
            let found = look(pid).unwrap();
            signal(&found, libc::SIGSTOP);
            let limit = Instant::now() + Duration::from_secs(10);
            while look(pid).unwrap().state != State::Stopped && Instant::now() < limit {}
            let before = platform::numbers(pid);
            std::thread::sleep(Duration::from_millis(20));
            // Those that have ended stay: the stopped one has not asked for their exit codes.
            let after = platform::numbers(pid);
            // SAFETY: the child has not been waited for, so the number is still its own.
            unsafe {
                libc::kill(-pid, libc::SIGKILL);
                libc::waitpid(pid, std::ptr::null_mut(), 0);
            }
            after.iter().any(|p| !before.contains(p))
        });
        assert_eq!(late.count(), 0);
    }

    /// macOS does this to a stopped group when a process of it ends that launchd has inherited.
    #[test]
    fn a_job_that_goes_on_while_it_is_stopped_is_stopped_again() {
        let mut job = Command::new("sh");
        let job = job.args(["-c", "sleep 60; true"]).process_group(0);
        let mut job = job.spawn().unwrap();
        let pid = job.id() as i32;
        let goes_on = std::thread::spawn(move || {
            let limit = Instant::now() + Duration::from_secs(10);
            while look(pid).is_none_or(|p| p.state != State::Stopped) && Instant::now() < limit {
                std::thread::sleep(POLL);
            }
            // SAFETY: the job has not been waited for, so the number is still its own.
            unsafe { libc::kill(pid, libc::SIGCONT) };
        });
        SLOW.set(Duration::from_millis(50));
        let begin = Instant::now();
        let left = end_rest(pid, |_| true, false, begin + Duration::from_secs(30));
        let took = begin.elapsed();
        SLOW.set(Duration::ZERO);
        goes_on.join().unwrap();
        let state = look(pid).map(|p| p.state);
        job.kill().unwrap();
        job.wait().unwrap();

        assert_eq!(left.unwrap(), None);
        assert!(took < Duration::from_secs(20), "{took:?} {state:?}");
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

    /// What has a session of its own goes on, also when its leader has ended and nobody has collected it. macOS
    /// does not tell the session of such a leader, so there it is in the list of what is ended.
    #[test]
    fn a_detached_process_goes_on_when_the_job_cannot_be_ended_as_a_whole() {
        // A process of the job that cannot be ended, as for `cancel` and after a crash, and no time left.
        let cases = [(true, false, 3), (true, true, 3), (false, false, 0)];
        let after = cases.map(|(refuses, hold, secs)| {
            let dir = std::env::temp_dir().join(format!("qrun-detached-{}", own_pid()));
            std::fs::create_dir_all(&dir).unwrap();
            // The leader ends after the shell has become a `sleep`, which collects nothing.
            let script = "perl -MPOSIX -e 'POSIX::setsid(); exec @ARGV' \
                          sh -c 'sleep 60 & echo $! >detached; sleep 0.5' &
                          sleep 60 & echo $! >other; exec sleep 60";
            let mut job = Command::new("bash");
            let job = job.args(["-c", script]).current_dir(&dir);
            let mut job = job.process_group(0).spawn().unwrap();
            let read = |name: &str| {
                let pid = std::fs::read_to_string(dir.join(name)).ok()?;
                look(pid.trim().parse().ok()?)
            };
            let ended = |pid| look(pid).is_some_and(|l| l.state == State::Ended);
            let limit = Instant::now() + Duration::from_secs(10);
            let (detached, other) = loop {
                match (read("detached"), read("other")) {
                    (Some(d), Some(o)) if d.group != job.id() as i32 && ended(d.group) => {
                        break (d, o)
                    }
                    _ => assert!(Instant::now() < limit, "not started"),
                }
                std::thread::sleep(POLL);
            };

            REFUSES.set(if refuses { other.pid } else { 0 });
            let deadline = Instant::now() + Duration::from_secs(secs);
            let left = end_rest(job.id() as i32, |_| true, hold, deadline).unwrap();
            REFUSES.set(0);
            // A signal takes a moment.
            std::thread::sleep(Duration::from_millis(100));
            let state = again(&detached).map(|p| p.state);
            for p in [&detached, &other] {
                signal(p, libc::SIGKILL);
            }
            job.kill().unwrap();
            job.wait().unwrap();
            std::fs::remove_dir_all(&dir).unwrap();
            assert!(!refuses || left.is_some_and(|p| p.pid == other.pid));
            state
        });
        assert_eq!(after, [Some(State::Runs); 3]);
    }

    /// The one that cannot be ended is outside the job's own group, so nothing in that group is ended before it.
    #[test]
    fn what_is_outside_the_group_of_a_job_is_ended_first() {
        let script = "sleep 60 & set -m; sleep 60 & echo $!; exec >&-; wait; true";
        let mut job = Command::new("bash");
        let job = job.args(["-c", script]).process_group(0);
        let mut job = job.stdout(std::process::Stdio::piped()).spawn().unwrap();
        let group = job.id() as i32;
        let mut line = String::new();
        let mut from = io::BufReader::new(job.stdout.take().unwrap());
        io::BufRead::read_line(&mut from, &mut line).unwrap();
        let outside: i32 = line.trim().parse().unwrap();
        let own = || {
            let all = all().unwrap();
            let own = all.iter().filter(|p| p.group == group);
            own.filter(|p| p.state != State::Ended).count()
        };
        let before = own();

        REFUSES.set(outside);
        let deadline = Instant::now() + Duration::from_secs(10);
        let left = end_rest(group, |_| true, true, deadline).unwrap();
        REFUSES.set(0);
        let after = own();
        let deadline = Instant::now() + Duration::from_secs(10);
        let last = end_rest(group, |_| true, true, deadline).unwrap();
        let at_last = own();
        job.kill().unwrap();
        job.wait().unwrap();

        assert_eq!(left.map(|p| p.pid), Some(outside));
        assert_eq!((before, after), (2, 2));
        assert_eq!((last, at_last), (None, 1));
    }

    /// Something else ends the first process while the one outside the group is being ended.
    #[test]
    fn what_was_stopped_is_ended_also_if_the_first_process_ends_meanwhile() {
        // Without the first process the system sends SIGHUP to a group that is stopped, and lets it go on.
        let script = "trap '' HUP; sleep 60 & set -m; sleep 60 & echo $!; exec >&-; wait; true";
        let mut job = Command::new("bash");
        let job = job.args(["-c", script]).process_group(0);
        let mut job = job.stdout(std::process::Stdio::piped()).spawn().unwrap();
        let group = job.id() as i32;
        let mut line = String::new();
        let mut from = io::BufReader::new(job.stdout.take().unwrap());
        io::BufRead::read_line(&mut from, &mut line).unwrap();
        let outside = look(line.trim().parse().unwrap()).unwrap();
        let own = || {
            let mut own = all().unwrap();
            own.retain(|p| p.group == group && p.state != State::Ended);
            own
        };
        let before = own();
        let first = look(group).unwrap();

        // Asked with each look.
        let is_job = |g: &[Process]| {
            if !lives(&outside) && lives(&first) {
                signal(&first, libc::SIGKILL);
                while lives(&first) {
                    std::thread::sleep(POLL);
                }
                return false;
            }
            g.iter().any(|p| p.pid == group) && lives(&first)
        };
        let deadline = Instant::now() + Duration::from_secs(10);
        let left = end_rest(group, is_job, false, deadline).unwrap();
        let after = own();
        for p in &after {
            signal(p, libc::SIGKILL);
        }
        let _ = job.kill();
        job.wait().unwrap();

        assert_eq!(before.len(), 2);
        assert_eq!((left, after), (None, vec![]));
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

        // On Linux it can still be reading its program, which a signal does not interrupt.
        let goes_on = matches!(state, Some(State::Runs | State::Waits));
        assert!(left.is_none() && goes_on, "{left:?} {state:?}");
        let stopped = matches!(after, Some(State::Stopped | State::Waits));
        assert!(rest.is_none() && stopped, "{rest:?} {after:?}");
    }
}
