//! What jobs leave running. Every job records its process group before it starts. Once its first process has ended,
//! the daemon ends what is left of the group, before it starts the next job (`end_left`,
//! [decision](../docs/decisions/2026-12-25-a-finished-job-is-cleaned-up-as-pueue-notes-its-end.md)), and removes the
//! record. When a daemon dies, the next one ends the groups of the jobs that were running
//! ([decision](../docs/decisions/2026-12-24-end-jobs-of-a-dead-daemon.md)).
//!
//! `jobs/` in the daemon's directory holds one directory for each daemon (`DirName`). In it is a file for each job,
//! named after its process group. What has another name there is somebody else's, and stays as it is.
//!
//! The results that a daemon could not save lie there too (`results`), and on Linux what tells other containers and
//! sandboxes where the daemon runs (`place`), and what they ask it for (`end_on_request`).
//!
//! This code sends SIGKILL, so when something cannot be read it sends no signal, and no job starts.
use crate::config;
use crate::out;
use crate::place;
use crate::results::{self, Ended};
use crate::tree;
use chrono::{Local, Utc};
use pueue_lib::{State, Task, TaskResult, TaskStatus};
use std::cmp::Reverse;
use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

/// How long to wait for processes that were ended to be gone.
const END_LIMIT: Duration = Duration::from_secs(3);
/// How long what was killed at the very end of that time may take to be gone.
const GONE_LIMIT: Duration = Duration::from_millis(500);
const POLL: Duration = Duration::from_millis(20);
const TIDY_EVERY: Duration = Duration::from_secs(3600);
/// A record younger than this is never tidied away: its process group may just have started.
const TIDY_AGE: Duration = Duration::from_secs(60);
const ENDED: &str = ".ended";
/// Linux: what a command in another PID namespace asks the daemon for, by the job's process group (`place::serve`).
const CANCEL: &str = "cancel";

/// The name of a boot or family that could not be found out.
const UNKNOWN: &str = "unknown";

/// What tells one start of the system from another. What cannot be found out is `None`.
#[derive(Clone, Debug, Default, PartialEq)]
struct Boot {
    /// Another one after each start of the machine or the container. Linux can hide it from some processes and
    /// show it to others (`hidepid`).
    start: Option<String>,
    /// Linux: the start of the machine and the PID namespace, which every process can read. A container that was
    /// started again can have got the same one
    /// ([decision](../docs/decisions/2026-12-29-a-boot-is-also-known-by-its-pid-namespace.md)).
    space: Option<String>,
    /// Linux: `/proc` is that of another PID namespace, as for a command under `unshare --pid` without `--mount-proc`.
    from_inside: bool,
}

impl Boot {
    fn now() -> Boot {
        Boot {
            // What `DirName::read` would not know must not get into a name.
            start: platform::boot().filter(|s| is_start(s)),
            space: platform::space().filter(|s| is_space(s)),
            from_inside: platform::from_inside(),
        }
    }

    /// The name of the directory for the records of this daemon's jobs.
    fn dir_name(&self, family: Option<u64>, pid: u32) -> DirName {
        DirName {
            start: self.start.clone(),
            family,
            space: self.space.clone(),
            pid,
            ended: false,
        }
    }
}

/// The name of a daemon's directory in `jobs/`: `BOOT.FAMILY.PID`, on Linux `BOOT.FAMILY.SPACE.PID`, with `.ended` after
/// it once the next daemon has taken it over. This is the only place that knows the form. An older qrun reads the first
/// two parts and the last one of a newer one's.
#[derive(Clone, Debug, PartialEq)]
struct DirName {
    /// `Boot::start`.
    start: Option<String>,
    /// `Process::family` of the daemon.
    family: Option<u64>,
    /// `Boot::space`. A qrun from before 2026-12-29 does not write it.
    space: Option<String>,
    pid: u32,
    ended: bool,
}

impl std::fmt::Display for DirName {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        let start = self.start.as_deref().unwrap_or(UNKNOWN);
        let family = self.family.map_or(UNKNOWN.into(), |f| f.to_string());
        write!(f, "{start}.{family}.")?;
        if let Some(space) = &self.space {
            write!(f, "{space}.")?;
        }
        write!(f, "{}{}", self.pid, if self.ended { ENDED } else { "" })
    }
}

impl DirName {
    /// `None` for a name that no qrun gives.
    fn read(name: &str) -> Option<DirName> {
        fn known<T>(part: &str, read: impl Fn(&str) -> Option<T>) -> Option<Option<T>> {
            match part {
                UNKNOWN => Some(None),
                _ => read(part).map(Some),
            }
        }
        let text = |part: &str, is: fn(&str) -> bool| is(part).then(|| part.to_string());
        let base = name.strip_suffix(ENDED);
        let parts: Vec<&str> = base.unwrap_or(name).split('.').collect();
        let (start, family, space, pid) = match parts[..] {
            [start, family, pid] => (start, family, None, pid),
            [start, family, space, pid] => (start, family, Some(space), pid),
            _ => return None,
        };
        let read = DirName {
            start: known(start, |s| text(s, is_start))?,
            family: known(family, |f| f.parse().ok())?,
            space: match space {
                Some(space) => Some(text(space, is_space)?),
                None => None,
            },
            pid: pid.parse().ok()?,
            ended: base.is_some(),
        };
        // `+7` and `007` are numbers too.
        (read.to_string() == name).then_some(read)
    }

    /// The directories of daemons in `jobs`, by their whole names. A link is not one.
    fn list(jobs: &Path) -> io::Result<Vec<(PathBuf, DirName)>> {
        let mut all = vec![];
        for entry in fs::read_dir(jobs)? {
            let entry = entry?;
            let name = entry.file_name().to_str().and_then(DirName::read);
            if let Some(name) = name {
                if entry.file_type()?.is_dir() {
                    all.push((entry.path(), name));
                }
            }
        }
        Ok(all)
    }
}

/// The start of a system: a UUID on macOS, and on Linux a UUID and a number. The first qrun left the UUID out if it
/// could not read it.
fn is_start(text: &str) -> bool {
    let (uuid, rest) = split_uuid(text);
    match rest.strip_prefix('-') {
        Some(number) => is_number(number),
        None => uuid && rest.is_empty(),
    }
}

/// A UUID and the number of a PID namespace.
fn is_space(text: &str) -> bool {
    let (uuid, rest) = split_uuid(text);
    uuid && rest.strip_prefix('-').is_some_and(is_number)
}

fn is_number(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit())
}

/// Whether the text begins with a UUID, and what follows it.
fn split_uuid(text: &str) -> (bool, &str) {
    let is_uuid = |text: &str| {
        text.bytes().enumerate().all(|(at, b)| match at {
            8 | 13 | 18 | 23 => b == b'-',
            _ => b.is_ascii_hexdigit(),
        })
    };
    match text.split_at_checked(36) {
        Some((uuid, rest)) if is_uuid(uuid) => (true, rest),
        _ => (false, text),
    }
}

/// A live process. What the system does not let us read is `None`.
#[derive(Clone, Debug, PartialEq)]
struct Process {
    pid: i32,
    /// What all processes that come from one daemon share. On macOS those of the next daemon under
    /// the same launchd label have it too, so it says that a process comes from this queue's daemon,
    /// not from which one.
    family: Option<u64>,
    /// In a unit of the platform's own, the same as in `Record`.
    start: Option<u64>,
    /// macOS: it runs nothing any more and takes no signal, but still holds what it had open, such as a port.
    ending: bool,
}

/// What the processes of a daemon are known by.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Family {
    /// `Process::family` of each of them, if it is known.
    number: Option<u64>,
    view: View,
}

/// What the numbers in the records of a daemon mean to this process.
#[derive(Clone, Copy, Debug, PartialEq)]
enum View {
    /// The same as to that daemon, or nobody can tell.
    Same,
    /// That daemon ran in another PID namespace. A process with these numbers can be somebody else's, so none gets a signal.
    Other,
    /// As `Other`, and `/proc` is not that of this namespace. It shows the job, but by numbers that cannot be used here.
    Inside,
    /// As `Inside`, and `/proc` hides processes, so it proves nothing that it shows none.
    Blind,
}

impl Family {
    fn of(number: Option<u64>) -> Family {
        let view = View::Same;
        Family { number, view }
    }

    /// That of the jobs of this process.
    fn own() -> Family {
        Family::of(platform::family(std::process::id() as i32))
    }
}

/// What a job wrote down before it started.
#[derive(Clone, Debug, PartialEq)]
struct Record {
    /// The process group, which is also the process id of its leader, the job's first process.
    pgid: i32,
    /// The place in its group, which it had to itself while it ran.
    group: String,
    worker: String,
    time: SystemTime,
    /// The leader started at this time or before.
    start: u64,
}

impl Record {
    /// `None` for a file that is no record: a job runs only once it has seen its whole record.
    fn read(path: &Path) -> io::Result<Option<Record>> {
        let name = path.file_name().and_then(|n| n.to_str());
        let Some(pgid) = name.and_then(|n| n.parse().ok()).filter(|p| may_end(*p)) else {
            return Ok(None);
        };
        let text = fs::read(path)?;
        let text = String::from_utf8_lossy(&text);
        let meta = fs::metadata(path)?;
        let time = meta.modified()?;
        let parts = text.split_once('\n');
        let parts = parts.and_then(|(stat, place)| Some((stat, place.split_once(' ')?)));
        Ok(parts.map(|(stat, (worker, group))| Record {
            pgid,
            group: group.into(),
            worker: worker.into(),
            time,
            start: platform::recorded_start(stat, &meta),
        }))
    }

    fn is_at_place_of(&self, task: &Task) -> bool {
        task.envs.get("PUEUE_GROUP") == Some(&self.group)
            && task.envs.get("PUEUE_WORKER_ID") == Some(&self.worker)
    }
}

fn records(dir: &Path) -> io::Result<Vec<Record>> {
    let mut all = vec![];
    for entry in fs::read_dir(dir)? {
        all.extend(Record::read(&entry?.path())?);
    }
    Ok(all)
}

/// Whether this can be the process group of a job of an earlier daemon. To `kill`, 0 means our own
/// group, -1 every process of the user, and 1 is the group of the system's first process.
fn may_end(pgid: i32) -> bool {
    // SAFETY: no pointers.
    pgid > 1 && pgid != unsafe { libc::getpgrp() }
}

/// The only place here that sends a signal to a process group. `tree` sends them to the groups that other processes of a
/// job lead, and to single processes.
/// It gets one only if it is the job.
fn kill_group(record: &Record, family: Family) {
    let pgid = record.pgid;
    #[cfg(test)]
    if tree::look(tree::REFUSES.get()).is_some_and(|p| p.group == pgid) {
        return;
    }
    let record = record.clone();
    tree::in_time(move || {
        let is_job = group(pgid).is_ok_and(|g| whose(&record, family, &g) == Whose::Job);
        if may_end(pgid) && is_job {
            // SAFETY: no pointers, and the number is that of one process group, not our own.
            unsafe { libc::kill(-pgid, libc::SIGKILL) };
        }
    });
}

/// Whether the process exists, or the process group if the number is negative, also if we may not send it a
/// signal.
fn exists(number: i32) -> bool {
    // SAFETY: no pointers. Signal 0 is not sent.
    let r = unsafe { libc::kill(number, 0) };
    r == 0 || io::Error::last_os_error().raw_os_error() != Some(libc::ESRCH)
}

/// The processes of a process group, without those of which only the exit code is left.
fn group(pgid: i32) -> io::Result<Vec<Process>> {
    if pgid <= 1 {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let living = list_again(|| platform::group(pgid), || exists(-pgid));
    #[cfg(test)]
    let living = living.map(|mut all| {
        let hangs = |p: &&mut Process| p.pid == tree::HANGS.get();
        all.iter_mut().filter(hangs).for_each(|p| p.ending = true);
        all
    });
    living
}

/// The live processes that `list` finds. It also returns the numbers of those that have ended by the time it looks at
/// them. Such a one may have started another process after the list was made, so an empty group is one where a
/// second list shows nothing new.
fn list_again(
    mut list: impl FnMut() -> io::Result<(Vec<Process>, Vec<i32>)>,
    exists: impl Fn() -> bool,
) -> io::Result<Vec<Process>> {
    let mut before: Vec<i32> = vec![];
    for _ in 0..10 {
        let (living, ended) = list()?;
        if !living.is_empty() {
            return Ok(living);
        }
        // The list is also empty when the system could not make it.
        if ended.is_empty() && exists() {
            return Err(io::Error::other("the process group cannot be listed"));
        }
        if ended.iter().all(|pid| before.contains(pid)) {
            return Ok(vec![]);
        }
        before = ended;
    }
    // The callers try again until their time is up.
    Err(io::Error::other("the process group changes all the time"))
}

/// The two lines that a job which could not be recorded prints, up to what differs. The commands know it by
/// them, also with a daemon of another version, so they stay as they are.
const NOT_RECORDED: &str = "qrun: this job did not run, because it cannot be recorded in ";
const IF_DELETED: &str = "qrun: if that directory was deleted, ";

/// Where a job could not be recorded, and the lines in which its shell said why, if all that `output` says is
/// that this is why it did not run. Anything else was printed by a job that ran.
pub fn not_recorded(output: &str) -> Option<(&str, String)> {
    let lines: Vec<&str> = output.strip_suffix('\n')?.split('\n').collect();
    let [errors @ .., line, last] = &lines[..] else {
        return None;
    };
    let place = line.strip_prefix(NOT_RECORDED)?;
    let known = last.starts_with(IF_DELETED) && errors.iter().all(|l| l.starts_with("sh: "));
    known.then(|| (place, errors.join("\n")))
}

/// The shell command by which pueue starts a job: it writes the record into `dir` and then becomes
/// the `sh -c COMMAND` that pueue would have started, in the same process. The shell has its path, because
/// the `PATH` here is that of the caller and may hold none. It sets no variable, as that could change one
/// of the job's. If the record is not there afterwards the job must not run:
/// nobody could end it, or a new daemon has already looked for such jobs.
///
/// The shell would read a command that begins with `-` or `+` as its own options, so `--` stands before such a
/// one. It does not stand before the others, because `ps` would show it.
///
/// The line for a deleted directory does not name this process: whoever reads it can be in another container, where
/// the number is that of another process.
///
/// The job's input is empty: pueue gives it a pipe that is never closed, and a job that reads that would
/// never end.
///
/// `still` is another path of the same directory, which leads to it also after it was moved. It is used only when `dir`
/// is not that directory any more, because the lines above name the path. There can be the directory of another queue
/// by then, whose daemon would take the record for one of its own jobs.
pub fn shell_command(dir: &Path, still: Option<&Path>) -> Vec<String> {
    // pueue replaces what is in double braces.
    let inner = |dir: &Path| {
        let dir = dir.to_string_lossy().replace('\'', r"'\''");
        dir.replace('{', "{''")
    };
    let moved = still.map(inner).map_or(String::new(), |still| {
        format!(
            r#"[ "${{2%/*}}" -ef '{still}' ] || [ ! -d '{still}' ] || set -- "$1" '{still}'/$$
"#
        )
    });
    let script = format!(
        r#"set -- "$1" '{dir}'/$$
{moved}({stat} printf '%s\n%s %s' "$stat" "$PUEUE_WORKER_ID" "$PUEUE_GROUP") >|"$2" && [ -e "$2" ] || {{
echo "{NOT_RECORDED}$2" >&2
echo "{IF_DELETED}wait until no job runs and stop the daemon with kill (its process id is in ${{2%/jobs/*}}/pueue.pid; \
if it was started in another container, the number counts only there); the next command starts a new one" >&2
exit 125
}}
case $1 in [-+]*) exec /bin/sh -c -- "$1" </dev/null ;; esac
exec /bin/sh -c "$1" </dev/null"#,
        dir = inner(dir),
        stat = platform::READ_STAT,
    );
    let command = "{{ pueue_command_string }}".into();
    vec!["/bin/sh".into(), "-c".into(), script, "sh".into(), command]
}

fn is_running(task: &Task) -> bool {
    matches!(
        task.status,
        TaskStatus::Running { .. } | TaskStatus::Paused { .. }
    )
}

/// The records of the jobs that were running for the daemon that died, and of those it had started
/// without saving that. The first ones with pueue's id of the task. `state` is the queue as it saved it last,
/// at the time `saved`.
fn unfinished<'a>(
    records: &'a [Record],
    state: &State,
    saved: SystemTime,
) -> (Vec<(usize, &'a Record)>, Vec<&'a Record>) {
    let record_of = |t: &Task| {
        let same_place = |r: &&Record| r.is_at_place_of(t);
        let newest = records.iter().filter(same_place).max_by_key(|r| r.time);
        newest.map(|r| (t.id, r))
    };
    let running: Vec<(usize, &Record)> = state
        .tasks
        .values()
        .filter(|t| is_running(t))
        .filter_map(record_of)
        .collect();
    // pueue saves the queue right after it has started a job, and when a job has ended.
    let unsaved = |r: &&Record| r.time >= saved && !running.iter().any(|(_, known)| known == r);
    let unsaved = records.iter().filter(unsaved).collect();
    (running, unsaved)
}

/// Note in the queue that the job of this record, which the queue still calls queued, was killed.
/// Otherwise it would run a second time. It is the one that pueue takes first from its group. Returns
/// its id in pueue.
fn mark_killed(state: &mut State, record: &Record) -> Option<usize> {
    let queued = state.tasks.values_mut().filter_map(|t| match t.status {
        TaskStatus::Queued { enqueued_at } if t.group == record.group => Some((t, enqueued_at)),
        _ => None,
    });
    let first = queued.max_by_key(|(t, _)| (t.priority, Reverse(t.id)));
    let (task, enqueued_at) = first?;
    task.status = TaskStatus::Done {
        enqueued_at,
        start: record.time.into(),
        end: Local::now(),
        result: TaskResult::Killed,
    };
    Some(task.id)
}

/// Put the result of a job that has started into the queue.
fn set_result(task: &mut Task, ended: Ended) {
    if let TaskStatus::Running { enqueued_at, start }
    | TaskStatus::Paused { enqueued_at, start }
    | TaskStatus::Done {
        enqueued_at, start, ..
    } = task.status
    {
        task.status = TaskStatus::Done {
            enqueued_at,
            start,
            end: ended.time.into(),
            result: ended.result,
        };
    }
}

/// What the daemon before this one left in its directory in `jobs/`.
#[derive(Default)]
struct Left {
    records: Vec<Record>,
    /// By pueue's id of the task.
    results: BTreeMap<usize, Ended>,
    /// `None` if none of its processes can live any more.
    family: Option<Family>,
    /// Its directory, and what to say, if something lives that comes from that daemon and that cannot be found by the
    /// numbers in the records, because they are those of another PID namespace.
    away: Option<(PathBuf, Away)>,
}

/// Why the numbers in the records of a job that may live are of no use here.
#[derive(Clone, Copy)]
enum Away {
    /// It runs in another PID namespace.
    Elsewhere,
    /// The same, and this process sees the `/proc` from outside of its own one.
    Inside,
    /// It runs in this PID namespace, but `/proc` is that of another one.
    Unseen,
}

impl Left {
    fn read(dir: &Path, name: &DirName, boot: &Boot) -> io::Result<Left> {
        let records = records(dir)?;
        let family = family_of(name, boot, || an_older_process_lives(&records));
        let elsewhere = !name.count_here(boot);
        let held = place::is_held(dir).filter(|_| elsewhere);
        let is_shown = |f: &Family| matches!(f.view, View::Inside | View::Blind);
        let away = match (boot.from_inside, name.is_same_space(boot)) {
            (true, Some(true)) => Away::Unseen,
            (true, _) => Away::Inside,
            _ => Away::Elsewhere,
        };
        Ok(Left {
            results: results::noted(dir)?,
            // Without the lock the job is gone, or has closed its output. Only a `/proc` from outside can show the latter.
            family: family.filter(|f| held != Some(false) || is_shown(f)),
            away: held.filter(|h| *h).map(|_| (dir.into(), away)),
            records,
        })
    }

    fn end(&self, job: &mut Job, deadline: Instant) -> bool {
        let Some((dir, away)) = &self.away else {
            return self.family.is_none_or(|family| end(job, family, deadline));
        };
        // The lock does not tell whose it is, and what a finished job has left running holds nothing up.
        job.stays = None;
        while job.hold && place::is_held(dir) == Some(true) {
            if Instant::now() > deadline {
                job.stays = Some(match away {
                    Away::Inside => Stays::Outside(job.record.pgid),
                    Away::Unseen => Stays::Unseen,
                    Away::Elsewhere => Stays::Elsewhere,
                });
                return false;
            }
            std::thread::sleep(POLL);
        }
        true
    }

    /// End jobs that may still run, and with `hold` unset what is left of those that have ended. The error is about the
    /// first one that no job can start beside.
    fn end_jobs(&self, jobs: &mut [Job], deadline: Instant) -> Result<(), String> {
        let (blocks, left) = self.what_stays(jobs, deadline, GONE_LIMIT);
        left.iter().for_each(Stays::is_left);
        blocks.map_or(Ok(()), |stays| Err(stays.blocks()))
    }

    /// End these jobs. Returns the first one that no job can start beside, and what is left of the others, also after `gone`.
    fn what_stays(
        &self,
        jobs: &mut [Job],
        deadline: Instant,
        gone: Duration,
    ) -> (Option<Stays>, Vec<Stays>) {
        end_all(jobs, deadline, |job, deadline| self.end(job, deadline));
        let blocks = jobs.iter().filter(|j| j.hold).find_map(|j| j.stays);
        let left = jobs.iter().filter(|j| !j.hold).filter_map(|j| j.stays);
        (blocks, still_there(left.collect(), gone))
    }

    /// End the jobs that are left, and see to it that none of them runs again and that the queue has
    /// the right result of each. `killed` says that the daemon did not end by itself. Its jobs then
    /// count as killed with it. A daemon that ended by itself, because it could not save the queue,
    /// for example, may have seen a job end before that.
    fn settle(&self, killed: bool, state_file: &Path, deadline: Instant) -> Result<(), String> {
        let Some((mut state, saved)) = saved_state(state_file) else {
            // Nobody knows which of them were running.
            let mut all: Vec<Job> = self.records.iter().map(|r| Job::new(r, true)).collect();
            return self.end_jobs(&mut all, deadline);
        };
        let (running, unsaved) = unfinished(&self.records, &state, saved);
        // By the task that each record is of.
        let mut started: BTreeMap<usize, Option<&Record>> = (state.tasks.values())
            .filter(|t| is_running(t))
            .map(|t| (t.id, None))
            .collect();
        started.extend(running.iter().map(|(id, r)| (*id, Some(*r))));
        let mut jobs: Vec<(Option<usize>, &Record)> =
            running.iter().map(|(id, r)| (Some(*id), *r)).collect();
        for record in &unsaved {
            let id = mark_killed(&mut state, record);
            started.extend(id.map(|id| (id, Some(*record))));
            jobs.push((id, record));
        }
        let noted = |id: &usize| self.results.get(id).filter(|e| e.time >= saved).cloned();
        // If the daemon saw one end, nobody waits for what it has left.
        let finished = |id: Option<usize>| id.is_some_and(|id| noted(&id).is_some());
        let jobs = jobs.into_iter().map(|(id, r)| Job::new(r, !finished(id)));
        let mut jobs: Vec<Job> = jobs.collect();
        self.end_jobs(&mut jobs, deadline)?;
        let ended: Vec<&Record> = jobs.iter().filter(|j| j.first).map(|j| j.record).collect();
        self.end_finished(&running, &unsaved);
        let mut changed = !unsaved.is_empty();
        for (id, record) in started {
            let killed = killed || record.is_some_and(|r| ended.contains(&r));
            let result = noted(&id);
            // Killed is noted as well. pueue would take the job for killed, but only if it starts now. If
            // it does not, nothing tells the next daemon any more how this one ended.
            let result = result.unwrap_or_else(|| Ended {
                result: if killed {
                    TaskResult::Killed
                } else {
                    TaskResult::Errored
                },
                time: SystemTime::now(),
            });
            if let Some(task) = state.tasks.get_mut(&id) {
                set_result(task, result);
                changed = true;
            }
        }
        // Last, because the file is then newer than the records.
        if changed {
            save_state(&state, state_file)?;
        }
        Ok(())
    }

    /// End what is left of the other jobs, which had ended by the time the queue was saved. Mostly there is nothing:
    /// a daemon removes a record once it has done this itself, but one of an older qrun does not do it.
    fn end_finished(&self, running: &[(usize, &Record)], unsaved: &[&Record]) {
        let is_other =
            |r: &&Record| !unsaved.contains(r) && !running.iter().any(|(_, known)| known == r);
        let others: Vec<&Record> = self.records.iter().filter(is_other).collect();
        end_all_left(&others, |job, deadline| self.end(job, deadline));
    }
}

/// What could not be ended of a job.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Stays {
    /// It has left the process group of the job.
    Process(i32),
    Group(i32),
    /// A process group that the job has started, with a process in it that the system hides (`hidepid`).
    Hidden(i32),
    /// Nobody can tell whether this process group is the job.
    Unknown(i32),
    /// The same, and the number counts only outside this PID namespace.
    Outside(i32),
    /// Something of a job that ran in another PID namespace, where alone it can be ended.
    Elsewhere,
    /// Something of a job in this PID namespace, whose processes nobody can find here.
    Unseen,
}

impl Stays {
    /// Why no job can start, after a daemon has died.
    fn blocks(&self) -> String {
        // `ps -g` means something else on Linux, and dash does not take `kill -KILL --`.
        let (what, look, number) = match self {
            Stays::Process(pid) => (
                format!("cannot end process {pid}, which a job of a daemon that died has started"),
                format!("ps -p {pid}"),
                format!("{pid}"),
            ),
            Stays::Group(pgid) => (
                format!("cannot end process group {pgid}, a job of a daemon that died"),
                format!("pgrep -lf -g {pgid}"),
                format!("-- -{pgid}"),
            ),
            // Without `sudo`, `kill` ends what the user can see, says nothing of the rest, and that is lost then.
            Stays::Hidden(pgid) => {
                return format!(
                    "cannot end process group {pgid}, which a job of a daemon that died has started and /proc hides \
                     in part; no job starts before it is gone: look at it with `sudo pgrep -lf -g {pgid}`, then end \
                     it with `sudo kill -s KILL -- -{pgid}`"
                )
            }
            // Here, `kill` would end nothing, or somebody else.
            Stays::Outside(pgid) => {
                return format!(
                    "cannot tell from inside this PID namespace whether process group {pgid} outside of it, a job of a \
                     daemon that died, is gone; no job starts before it is: run `qrun status` outside of this \
                     namespace (not under `unshare --pid`), which ends the job or says what to do"
                )
            }
            Stays::Elsewhere => {
                return "a job of a daemon that died may still run in another PID namespace, such as that of another \
                        container; no job starts before it is gone: run `qrun status` where that daemon ran, which \
                        ends the job, or end that container"
                    .into()
            }
            Stays::Unseen => {
                return "a job of a daemon that died may still run, and cannot be found, because /proc is that of \
                        another PID namespace (`unshare --pid` without `--mount-proc`); no job starts before it is \
                        gone: end what it runs, or this PID namespace"
                    .into()
            }
            Stays::Unknown(pgid) => (
                format!("cannot tell whether process group {pgid} is a job of a daemon that died"),
                format!("pgrep -lf -g {pgid}"),
                format!("-- -{pgid}"),
            ),
        };
        format!(
            "{what}; no job starts before it is gone: look at it with `{look}`, then end it with \
             `kill -s KILL {number}`, with sudo if needed"
        )
    }

    /// The line for the daemon's log, where the job has ended and nobody waits for this.
    fn left(&self) -> String {
        let what = match self {
            Stays::Process(pid) => format!("cannot end process {pid}, which"),
            Stays::Group(pgid) | Stays::Hidden(pgid) => {
                format!("cannot end process group {pgid}, which")
            }
            Stays::Unknown(pgid) => {
                format!("cannot tell whether process group {pgid} is what")
            }
            Stays::Outside(pgid) => {
                format!(
                    "cannot tell whether process group {pgid} outside this PID namespace is what"
                )
            }
            Stays::Elsewhere | Stays::Unseen => {
                "cannot tell whether something in another PID namespace is what".into()
            }
        };
        format!("{what} a finished job has left running; the next job runs beside it\n")
    }

    fn is_left(&self) {
        let _ = out::stderr(self.left());
    }

    /// Whether it is still there. One that is ending runs nothing any more, but still holds its files: it counts only with
    /// `ending`.
    fn is_there(&self, ending: bool) -> bool {
        match self {
            // It cannot be listed. If it is another user's, the system refuses the signal, and that says it is there.
            Stays::Hidden(pgid) => exists(-pgid),
            Stays::Outside(_) | Stays::Elsewhere | Stays::Unseen => true,
            Stays::Process(pid) => tree::look(*pid).is_some_and(|p| p.state != tree::State::Ended),
            Stays::Group(pgid) | Stays::Unknown(pgid) => {
                group(*pgid).map_or(true, |all| all.iter().any(|p| ending || !p.ending))
            }
        }
    }
}

#[derive(Debug, PartialEq)]
enum Whose {
    Gone,
    /// Only processes that are ending are left.
    Ending,
    /// All its processes are those of the recorded job.
    Job,
    /// The number was given out again.
    Other,
    /// Something could not be read, or it is a mix.
    Unknown,
}

/// Whose the live processes of a process group are. `family` is that of the daemon that started the
/// recorded job. No number is given out while a process group has it.
fn whose(record: &Record, family: Family, group: &[Process]) -> Whose {
    if family.view == View::Blind {
        return Whose::Unknown;
    }
    let is_same = family.view == View::Same;
    let family = family.number;
    if group.is_empty() {
        return Whose::Gone;
    }
    let foreign = |p: &Process| family.is_some() && p.family.is_some() && p.family != family;
    let newer = |p: &Process| p.pid == record.pgid && p.start.is_some_and(|s| s > record.start);
    // The system does not tell the family of one that is ending.
    let living: Vec<&Process> = group.iter().filter(|p| !p.ending).collect();
    let all_foreign = !living.is_empty() && living.iter().all(|p| foreign(p));
    if !may_end(record.pgid) || group.iter().any(newer) || all_foreign {
        return Whose::Other;
    }
    if living.is_empty() {
        return Whose::Ending;
    }
    let own = |p: &Process| family.is_some() && p.family == family && p.start.is_some();
    if is_same && living.iter().all(|p| own(p)) {
        Whose::Job
    } else {
        Whose::Unknown
    }
}

/// A job that is to be ended, and what the tries so far have come to.
struct Job<'a> {
    record: &'a Record,
    /// Whether what is needed to find a process again that cannot be ended is left, stopped.
    hold: bool,
    /// Its first process was there, so that it is killed now.
    first: bool,
    /// What could not be ended so far.
    stays: Option<Stays>,
}

impl Job<'_> {
    fn new(record: &Record, hold: bool) -> Job<'_> {
        Job {
            record,
            hold,
            first: false,
            stays: None,
        }
    }
}

/// End a job the way `cancel` does, and wait until its processes are gone. False if the time was up before that and
/// another try can do more.
fn end(job: &mut Job, family: Family, deadline: Instant) -> bool {
    let (record, hold) = (job.record, job.hold);
    let pgid = record.pgid;
    let look = || group(pgid).map(|g| (whose(record, family, &g), g));
    let is_job = || matches!(look(), Ok((Whose::Job, _)));
    loop {
        let known = match look() {
            // Mostly some milliseconds. One that hangs there cannot be helped, and runs nothing.
            Ok((Whose::Ending, _)) if Instant::now() <= deadline => {
                std::thread::sleep(POLL);
                continue;
            }
            Ok((whose @ (Whose::Gone | Whose::Other | Whose::Ending), _)) => {
                // Without `hold`, what it was found by is gone by now.
                let outside = |s: &Stays| !hold && matches!(s, Stays::Process(_));
                job.stays = job.stays.filter(outside);
                return whose != Whose::Ending;
            }
            Ok((Whose::Job, group)) => {
                job.first |= group.iter().any(|p| p.pid == pgid && !p.ending);
                // The group last: without it nobody can tell any more what the job has started.
                match tree::end_rest(pgid, |_| is_job(), hold, deadline) {
                    Ok(Some(p)) if p.group != pgid => {
                        job.stays = Some(match p.state {
                            tree::State::Hidden => Stays::Hidden(p.group),
                            _ => Stays::Process(p.pid),
                        });
                        if !hold {
                            kill_group(record, family);
                        }
                    }
                    Ok(_) => {
                        job.stays = None;
                        kill_group(record, family);
                    }
                    Err(_) => job.stays = None,
                }
                true
            }
            Ok((Whose::Unknown, _)) | Err(_) => {
                job.stays = None;
                false
            }
        };
        if Instant::now() > deadline {
            let stays = job.stays.get_or_insert(match family.view {
                _ if known => Stays::Group(pgid),
                View::Same => Stays::Unknown(pgid),
                View::Other => Stays::Elsewhere,
                View::Inside | View::Blind => Stays::Outside(pgid),
            });
            // Without `hold`, nothing is left by which another try could find a process outside the group.
            return !hold && matches!(stays, Stays::Process(_));
        }
        std::thread::sleep(POLL);
    }
}

/// Until when the next one of `left` jobs may take, which have until `deadline` together: one that takes long leaves the
/// others their share of the time.
fn share(deadline: Instant, left: usize) -> Instant {
    let now = Instant::now();
    now + deadline.saturating_duration_since(now) / left as u32
}

/// End these jobs by `end`, which gets a deadline and returns false for one that was late. They have until `deadline`
/// together. Each gets its share, and those that were late share what the others did not need.
fn end_all(jobs: &mut [Job], deadline: Instant, end: impl Fn(&mut Job, Instant) -> bool) {
    let mut late: Vec<&mut Job> = jobs.iter_mut().collect();
    loop {
        let mut left = late.len();
        late.retain_mut(|job| {
            let until = share(deadline, left);
            left -= 1;
            !end(job, until)
        });
        if late.is_empty() || Instant::now() >= deadline {
            return;
        }
    }
}

/// End what finished jobs have left running, by `end` as in `end_all`. What cannot be ended is named in the log.
fn end_all_left(records: &[&Record], end: impl Fn(&mut Job, Instant) -> bool) {
    let mut jobs: Vec<Job> = records.iter().map(|r| Job::new(r, false)).collect();
    end_all(&mut jobs, Instant::now() + END_LIMIT, end);
    let stay = still_there(jobs.iter().filter_map(|j| j.stays).collect(), GONE_LIMIT);
    stay.iter().for_each(Stays::is_left);
}

/// What of this stays, also after this time. The last signal may have been sent just as the time was up, so
/// that `end` did not see what came of it.
fn still_there(mut stay: Vec<Stays>, limit: Duration) -> Vec<Stays> {
    let until = Instant::now() + limit;
    loop {
        // The next job could need what one that is ending still holds, such as a port.
        stay.retain(|s| s.is_there(true));
        if stay.is_empty() || Instant::now() > until {
            stay.retain(|s| s.is_there(false));
            return stay;
        }
        std::thread::sleep(POLL);
    }
}

/// Whether the first process of a job of this daemon has ended, also if its exit code was not read yet. When in
/// doubt it has not: then the job may still run.
fn has_ended(record: &Record, family: Family) -> bool {
    match tree::look(record.pgid) {
        // The system can hide a process of another user.
        None => !exists(record.pgid),
        Some(p) if p.state == tree::State::Ended => true,
        // A child of the daemon is a job, whatever its record says.
        Some(p) if p.parent == std::process::id() as i32 => false,
        // A debugger can have become its parent. Otherwise the number was given out again.
        Some(_) => group(record.pgid).is_ok_and(|mut first| {
            first.retain(|p| p.pid == record.pgid);
            matches!(whose(record, family, &first), Whose::Other | Whose::Gone)
        }),
    }
}

/// End what the finished jobs of this daemon have left running, and remove their records. pueue calls this, by its
/// log, once it has read the exit code of a job and before anything else: it holds its lock, so nobody sees the
/// result yet, and no job starts. `dir` is where the jobs record themselves.
///
/// pueue tells of jobs that have ended together one by one, but has read the exit codes of all of them before. So the first
/// call ends what all of these have left, within one time limit.
///
/// `note` is called before the first signal. `is_saved` says whether the queue was saved since this time, at which a job
/// started. If not, the next daemon needs the record, or it would run that job again.
pub fn end_left(dir: &Path, note: impl Fn(), is_saved: impl Fn(SystemTime) -> bool) {
    let family = Family::own();
    let unread = |e: io::Error| {
        let dir = config::named(dir);
        let dir = dir.display();
        let _ = out::stderr(format!(
            "cannot tell what a finished job has left running: {dir}: {e}\n"
        ));
    };
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(e) => return unread(e),
    };
    let mut finished = vec![];
    for path in entries.flatten().map(|e| e.path()) {
        match Record::read(&path) {
            Ok(Some(record)) if has_ended(&record, family) => finished.push((path, record)),
            Ok(_) => (),
            Err(e) => unread(e),
        }
    }
    let records: Vec<&Record> = finished.iter().map(|(_, r)| r).collect();
    if records.iter().any(|r| exists(-r.pgid)) {
        note();
    }
    end_all_left(&records, |job, deadline| end(job, family, deadline));
    for (path, record) in &finished {
        if is_saved(record.time) {
            let _ = fs::remove_file(path);
        }
    }
}

/// A job that runs for the live daemon.
pub enum Running {
    /// By its first process.
    Here(tree::Process),
    /// Only the daemon can find its processes: `/proc` or the PID namespace is another one here. By the directory of its
    /// record and its process group.
    Elsewhere(PathBuf, i32),
}

/// The directory of the live daemon in `jobs/`.
fn current(daemon_dir: &Path) -> Option<(PathBuf, DirName)> {
    let dirs = DirName::list(&daemon_dir.join("jobs")).ok()?;
    dirs.into_iter().find(|(_, name)| !name.ended)
}

/// What a job in `folder`, a path without links, finds at the live daemon.
pub fn files(daemon_dir: &Path, folder: &Path) -> io::Result<place::Files> {
    let same = Ok(place::Files::Same);
    if cfg!(target_os = "macos") {
        return same;
    }
    current(daemon_dir).map_or(same, |(dir, _)| place::files(&dir, folder))
}

impl Running {
    /// The job at this place, which the caller has to know to run. `None` if it has not recorded itself yet,
    /// if its first process has ended, or if this is not a process of that daemon.
    pub fn at(daemon_dir: &Path, group: &str, worker: &str) -> Option<Running> {
        let (dir, name) = current(daemon_dir)?;
        let boot = Boot::now();
        let mut records = records(&dir).ok()?;
        let family = family_of(&name, &boot, || an_older_process_lives(&records));
        records.retain(|r| r.group == group && r.worker == worker);
        let record = records.into_iter().max_by_key(|r| r.time)?;
        // An older qrun has no such pipe.
        if !name.count_here(&boot) && dir.join(CANCEL).exists() {
            return Some(Running::Elsewhere(dir, record.pgid));
        }
        let family = family?;
        let mut first = self::group(record.pgid).ok()?;
        first.retain(|p| p.pid == record.pgid);
        let is_job = whose(&record, family, &first) == Whose::Job;
        let first = tree::look(record.pgid)?;
        (is_job && u32::try_from(first.parent) == Ok(name.pid)).then_some(Running::Here(first))
    }

    /// End all of it but its first process, which then waits, stopped, for its own end. On macOS that one can be
    /// ended here as well (`tree::end_rest`).
    pub fn end_rest(&self) {
        // What cannot be ended here cannot be ended by the daemon either.
        let _ = match self {
            Running::Here(first) => end_rest(first, Instant::now() + END_LIMIT).map(|_| ()),
            // It does what `end_rest` does.
            Running::Elsewhere(dir, pgid) => {
                let limit = END_LIMIT + GONE_LIMIT;
                place::ask_as(dir, CANCEL, &pgid.to_string(), b"", limit).map(|_| ())
            }
        };
    }

    pub fn end_first(&self) {
        // The daemon has ended the other one, if it still ran.
        if let Running::Here(first) = self {
            tree::signal(first, libc::SIGKILL);
        }
    }
}

/// End the jobs of this daemon that a command in another PID namespace is about to cancel, which cannot do it itself.
/// `dir` is where the jobs record themselves.
fn end_on_request(dir: &Path) {
    // Nor could this daemon.
    if cfg!(target_os = "macos") || platform::from_inside() {
        return;
    }
    let jobs = dir.to_path_buf();
    // Without it all is as with an older qrun.
    let _ = place::serve(dir, CANCEL, move |id, _| {
        let me = std::process::id() as i32;
        let is_job = |p: &tree::Process| {
            p.parent == me && p.group == p.pid && jobs.join(p.pid.to_string()).exists()
        };
        let first = id.parse().ok().and_then(tree::look).filter(is_job);
        if let Some(first) = first {
            let _ = end_rest(&first, Instant::now() + END_LIMIT);
        }
        String::new()
    });
}

/// `tree::end_rest` for a job whose first process lives.
fn end_rest(first: &tree::Process, deadline: Instant) -> io::Result<Option<tree::Process>> {
    let same = |p: &tree::Process| (p.start, p.parent) == (first.start, first.parent);
    let is_first = |p: &tree::Process| p.pid == first.pid && same(p);
    tree::end_rest(
        first.pid,
        |group| group.iter().any(is_first),
        false,
        deadline,
    )
}

/// End what the jobs of this daemon have started, just before pueue kills their process groups. pueue holds
/// its lock meanwhile, so it cannot collect a job, and the number of the job's first process stays its own.
/// `dir` is where the jobs record themselves.
pub fn end_rest_of_all(dir: &Path) {
    let deadline = Instant::now() + END_LIMIT;
    let me = std::process::id() as i32;
    // The daemon starts nothing but jobs. Only as the first process of a container it is also given what
    // others have left. A job that has just started may have no record yet.
    let is_job = |p: &tree::Process| me != 1 || dir.join(p.pid.to_string()).exists();
    let mut jobs = tree::all().unwrap_or_default();
    jobs.retain(|p| p.parent == me && p.group == p.pid && is_job(p));
    let count = jobs.len();
    for (done, first) in jobs.into_iter().enumerate() {
        let left = match end_rest(&first, share(deadline, count - done)) {
            Ok(None) => continue,
            Ok(Some(p)) => format!("process {}, which a job has started", p.pid),
            Err(e) => format!("what a job has started: {e}"),
        };
        let _ = out::stderr(format!("cannot end {left}\n"));
    }
}

impl DirName {
    /// `None` if one of the two is not known, as for `is_same_space`.
    fn is_same_start(&self, now: &Boot) -> Option<bool> {
        Some(self.start.as_deref()? == now.start.as_deref()?)
    }

    fn is_same_space(&self, now: &Boot) -> Option<bool> {
        Some(self.space.as_deref()? == now.space.as_deref()?)
    }

    /// Whether the process ids in the records are those in this `/proc`.
    fn count_here(&self, now: &Boot) -> bool {
        let start = self.is_same_start(now);
        let space = self.is_same_space(now);
        !now.from_inside && start != Some(false) && space.or(start) == Some(true)
    }
}

/// What the processes of an earlier daemon are known by, from the name of its directory, or `None` if the machine was
/// restarted since, so that there are none. Without a number it is not known.
///
/// `older_lives` says whether a process lives that is older than one of the records of that daemon. Then the container
/// was not started again since.
///
/// The PID namespace is another one after a restart of the container, but also for a command under `unshare --pid`, and
/// then the jobs live. The numbers in the records do not count there, so nothing is taken for the job. The family still
/// tells who is somebody else, such as a process that has the number of a job in a namespace that is gone.
fn family_of(name: &DirName, now: &Boot, older_lives: impl Fn() -> bool) -> Option<Family> {
    let space = name.space.as_deref();
    let machine = |space: &str| space.rsplit_once('-').map(|(m, _)| m.to_string());
    let is_same_machine = || space.and_then(machine) == now.space.as_deref().and_then(machine);
    let is_same_space = name.is_same_space(now);
    // Where the first process can be seen, so mostly can the others.
    let blind = now.from_inside && now.start.is_none() && is_same_space != Some(true);
    let is_known = match (name.is_same_start(now), is_same_space) {
        (Some(false), _) => return None,
        // Older processes can be hidden as well.
        (None, Some(false)) if !is_same_machine() || !(blind || older_lives()) => return None,
        (_, Some(false)) | (Some(true), _) => true,
        (None, Some(true)) => space.is_some_and(is_of_machine) || older_lives(),
        (None, None) => false,
    };
    Some(Family {
        number: name.family.filter(|_| is_known),
        view: match is_same_space {
            _ if blind => View::Blind,
            Some(false) if now.from_inside => View::Inside,
            Some(false) => View::Other,
            _ => View::Same,
        },
    })
}

/// Whether this is the first PID namespace, which lives as long as the machine runs. The kernel gives it this number
/// (`PROC_PID_INIT_INO`) and never gives it to another one.
fn is_of_machine(space: &str) -> bool {
    space.ends_with("-4026531836")
}

/// Whether a process lives that started before the newest of these jobs, or is that job. Only for Linux, where both
/// times count from the start of the machine, not of the container.
fn an_older_process_lives(records: &[Record]) -> bool {
    // The highest number stands for a start that could not be read.
    let known = records.iter().map(|r| r.start).filter(|s| *s < u64::MAX);
    known.max().is_some_and(|newest| {
        let all = tree::all().unwrap_or_default();
        all.iter().any(|p| p.start <= newest)
    })
}

/// End what the daemons before this one left running, delete their directories, and make the directory for the records of this
/// one's jobs. The caller holds the lifetime lock and has not started pueue, which overwrites the
/// queue file. What fails here is done again by the next daemon. `killed` is that of `Left::settle`.
pub fn take_over(daemon_dir: &Path, killed: bool) -> Result<PathBuf, String> {
    let jobs = daemon_dir.join("jobs");
    let failed = |e: io::Error| format!("cannot use {}: {e}", config::named(&jobs).display());
    fs::create_dir_all(&jobs).map_err(failed)?;
    let mut old = vec![];
    for (path, mut name) in DirName::list(&jobs).map_err(failed)? {
        // From here on a job that is just starting finds no place for its record, and ends.
        name.ended = true;
        let ended = jobs.join(name.to_string());
        fs::rename(&path, &ended).map_err(failed)?;
        old.push((ended, name));
    }
    let boot = Boot::now();
    let deadline = Instant::now() + END_LIMIT;
    let state_file = daemon_dir.join("state.json");
    if old.is_empty() {
        // Somebody deleted it.
        Left::default().settle(killed, &state_file, deadline)?;
    }
    for (dir, name) in old {
        let left = Left::read(&dir, &name, &boot).map_err(failed)?;
        left.settle(killed, &state_file, deadline)?;
        fs::remove_dir_all(&dir).map_err(failed)?;
    }
    give_up_elsewhere(&state_file)?;
    let pid = std::process::id();
    let dir = jobs.join(boot.dir_name(platform::family(pid as i32), pid).to_string());
    fs::create_dir(&dir).map_err(failed)?;
    place::keep(&dir);
    end_on_request(&dir);
    Ok(dir)
}

fn saved_state(path: &Path) -> Option<(State, SystemTime)> {
    let saved = fs::metadata(path).ok()?.modified().ok()?;
    Some((read_state(path).ok()?, saved))
}

fn save_state(state: &State, path: &Path) -> Result<(), String> {
    let failed = |e: io::Error| format!("cannot write {}: {e}", config::named(path).display());
    let new = path.with_extension("json.qrun");
    let text = serde_json::to_vec(state).map_err(|e| failed(e.into()))?;
    let written = fs::write(&new, text).and_then(|_| fs::rename(&new, path));
    written.map_err(|e| {
        let _ = fs::remove_file(&new);
        failed(e)
    })
}

/// Why a queued job does not run any more. It stands after `cannot start in /work: `.
const OTHER_FOLDER: &str = "the daemon that ran when this was queued has ended, and the one that runs now is in another \
                            container or sandbox, or outside of one, where this is another folder; run the command again";

/// Give up the queued jobs whose folder is another one where this daemon runs: they would run with the wrong files.
fn give_up_elsewhere(state_file: &Path) -> Result<(), String> {
    if cfg!(target_os = "macos") {
        return Ok(());
    }
    let Some((mut state, _)) = saved_state(state_file) else {
        return Ok(());
    };
    let mut changed = false;
    for task in state.tasks.values_mut() {
        let now = Local::now();
        let enqueued_at = match task.status {
            TaskStatus::Queued { enqueued_at } => enqueued_at,
            TaskStatus::Stashed { .. } => now,
            _ => continue,
        };
        let folder = task.envs.get(place::VARIABLE);
        if folder.is_some_and(|f| place::is_other(&task.path, f)) {
            task.status = TaskStatus::Done {
                enqueued_at,
                start: now,
                end: now,
                result: TaskResult::FailedToSpawn(OTHER_FOLDER.into()),
            };
            changed = true;
        }
    }
    match changed {
        true => save_state(&state, state_file),
        false => Ok(()),
    }
}

/// Read the queue file the way pueue does, so that both find the same files unreadable.
fn read_state(path: &Path) -> io::Result<State> {
    Ok(serde_json::from_str(&fs::read_to_string(path)?)?)
}

/// Rename a queue file that cannot be read, because pueue would overwrite it. Returns its new path, or
/// `None` if there is nothing to keep. The caller holds the lifetime lock and has not started pueue.
pub fn keep_unreadable(state_file: &Path) -> io::Result<Option<PathBuf>> {
    match read_state(state_file) {
        Ok(_) => return Ok(None),
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(_) => (),
    }
    // Down to the microsecond, so that it replaces no file that was kept before.
    let time = Utc::now().format("unreadable-%Y%m%d-%H%M%S%.6fZ");
    let kept = state_file.with_extension(format!("json.{time}"));
    fs::rename(state_file, &kept)?;
    Ok(Some(kept))
}

/// Remove the records of jobs that are gone, from time to time, for a daemon that runs for months.
pub fn keep_tidy(dir: PathBuf) {
    std::thread::spawn(move || loop {
        std::thread::sleep(TIDY_EVERY);
        tidy(&dir, SystemTime::now() - TIDY_AGE);
    });
}

fn tidy(dir: &Path, before: SystemTime) {
    for r in records(dir).unwrap_or_default() {
        if r.time < before && group(r.pgid).is_ok_and(|g| g.is_empty()) {
            let _ = fs::remove_file(dir.join(r.pgid.to_string()));
        }
    }
}

#[cfg(not(target_os = "macos"))]
pub(crate) use platform::fields;

#[cfg(target_os = "macos")]
mod platform {
    use super::*;
    use std::ffi::c_void;
    use std::os::unix::fs::MetadataExt;

    /// The time of the record is the time to go by.
    pub const READ_STAT: &str = "stat=;";

    pub fn recorded_start(_stat: &str, meta: &fs::Metadata) -> u64 {
        meta.mtime() as u64
    }

    /// Another one after each start of the machine.
    pub fn boot() -> Option<String> {
        let mut text = [0u8; 64];
        let mut size = text.len();
        let name = c"kern.bootsessionuuid".as_ptr();
        // SAFETY: the pointers are to locals, and `size` is the size of the buffer.
        let r = unsafe {
            let to = text.as_mut_ptr().cast();
            libc::sysctlbyname(name, to, &mut size, std::ptr::null_mut(), 0)
        };
        let text = String::from_utf8_lossy(&text[..size.min(64)]);
        let text = text.trim_end_matches('\0').replace('.', "-");
        (r == 0 && !text.is_empty()).then_some(text)
    }

    /// Nothing hides the other mark here.
    pub fn space() -> Option<String> {
        None
    }

    pub fn from_inside() -> bool {
        false
    }

    /// The process's coalition: launchd gives every job it starts one of its own, and its processes
    /// stay in it for life. No other launchd job gets the number before a restart of the machine. All
    /// launchd jobs share one session, so that would not tell them apart.
    pub fn family(pid: i32) -> Option<u64> {
        // <sys/proc_info.h> in the kernel's sources; not in the SDK.
        const PROC_PIDCOALITIONINFO: i32 = 20;
        let mut info = [0u64; 5];
        let size = std::mem::size_of_val(&info) as i32;
        // SAFETY: the buffer is a local of the given size.
        let got = unsafe {
            let to = info.as_mut_ptr().cast::<c_void>();
            libc::proc_pidinfo(pid, PROC_PIDCOALITIONINFO, 0, to, size)
        };
        (got == size && info[0] != 0).then_some(info[0])
    }

    /// `None` if it has ended.
    ///
    /// `proc_pidinfo` tells the family of every process, but of one that runs with the rights of another user, such as
    /// `sudo` or `top`, not the start. `sysctl` tells that of every process
    /// ([decision](../docs/decisions/2026-12-26-a-process-of-another-user-can-be-the-jobs-on-macos.md)).
    ///
    /// Asked like this, `proc_pidinfo` finds a process no more as soon as it begins to end, up to some 40 ms before its files
    /// are closed. `tree::look` shows it until then.
    pub fn process(pid: i32) -> Option<Process> {
        // Before the other call, which then shows that the process still lived.
        let family = family(pid);
        // SAFETY: the struct is plain numbers, and the buffer is a local of the given size.
        let (info, got, size) = unsafe {
            let mut info: libc::proc_bsdinfo = std::mem::zeroed();
            let size = std::mem::size_of_val(&info) as i32;
            let to = (&raw mut info).cast::<c_void>();
            let got = libc::proc_pidinfo(pid, libc::PROC_PIDTBSDINFO, 0, to, size);
            (info, got, size)
        };
        let (start, ending) = if got == size {
            if info.pbi_status == libc::SZOMB {
                return None;
            }
            (Some(info.pbi_start_tvsec), false)
        } else {
            let ending = io::Error::last_os_error().raw_os_error() == Some(libc::ESRCH);
            match tree::look(pid) {
                Some(p) if p.state == tree::State::Ended => return None,
                None if ending => return None,
                // Without a start nobody can tell whose it is.
                _ => (tree::started(pid), ending),
            }
        };
        Some(Process {
            pid,
            family,
            start,
            ending,
        })
    }

    /// The processes that live, and the numbers of those that have ended.
    pub fn group(pgid: i32) -> io::Result<(Vec<Process>, Vec<i32>)> {
        let (mut living, mut ended) = (vec![], vec![]);
        for pid in tree::pids(Some(pgid)) {
            match process(pid) {
                Some(p) => living.push(p),
                None => ended.push(pid),
            }
        }
        Ok((living, ended))
    }
}

#[cfg(not(target_os = "macos"))]
mod platform {
    use super::*;

    /// The shell's own line in `/proc`, which holds its start time.
    pub const READ_STAT: &str = "read -r stat <\"/proc/$$/stat\";";

    /// The part of a line in `/proc/PID/stat` after the program's name, which can hold anything.
    pub fn fields(stat: &str) -> Vec<&str> {
        let rest = stat.rsplit_once(')').map_or("", |(_, rest)| rest);
        rest.split_whitespace().collect()
    }

    /// In ticks since the machine started, so that a change of the clock does not matter.
    fn start(fields: &[&str]) -> Option<u64> {
        fields.get(19)?.parse().ok()
    }

    pub fn recorded_start(stat: &str, _meta: &fs::Metadata) -> u64 {
        start(&fields(stat)).unwrap_or(u64::MAX)
    }

    /// Another one after each start of the machine. Also in a container it is that of the machine.
    fn machine() -> Option<String> {
        let id = fs::read_to_string("/proc/sys/kernel/random/boot_id").ok()?;
        Some(id.trim().into())
    }

    /// Another one after each start of the machine or the container.
    pub fn boot() -> Option<String> {
        let init = start(&fields(&fs::read_to_string("/proc/1/stat").ok()?))?;
        Some(format!("{}-{init}", machine()?))
    }

    pub fn space() -> Option<String> {
        // `pid:[4026531836]`. Not by `stat`, which gives another number at each look in gVisor.
        let link = fs::read_link("/proc/self/ns/pid").ok()?;
        let number = link.to_str()?.strip_prefix("pid:[")?.strip_suffix(']')?;
        let number: u64 = number.parse().ok()?;
        Some(format!("{}-{number}", machine()?))
    }

    /// Whether `/proc` is that of another PID namespace. Then this process has another number there, or none.
    pub fn from_inside() -> bool {
        let own = std::process::id().to_string();
        fs::read_link("/proc/self").map_or(true, |link| link != Path::new(&own))
    }

    /// The process's session. The daemon leads one of its own.
    pub fn family(pid: i32) -> Option<u64> {
        // SAFETY: no pointers.
        u64::try_from(unsafe { libc::getsid(pid) }).ok()
    }

    /// Its process group, and the process unless it has only its exit code left. `None` if it is
    /// gone.
    fn look(pid: i32) -> Option<(i32, Option<Process>)> {
        let unread = || {
            // SAFETY: no pointers.
            let pgid = unsafe { libc::getpgid(pid) };
            let process = Process {
                pid,
                family: family(pid),
                start: None,
                ending: false,
            };
            (pgid > 0).then_some((pgid, Some(process)))
        };
        let Ok(stat) = fs::read_to_string(format!("/proc/{pid}/stat")) else {
            return unread();
        };
        let fields = fields(&stat);
        let number = |i: usize| fields.get(i).and_then(|f| f.parse::<u64>().ok());
        let Some(pgid) = number(2) else {
            return unread();
        };
        let process = Process {
            pid,
            family: number(3),
            start: start(&fields),
            ending: false,
        };
        let ended = tree::state(pid, &fields) == Some(tree::State::Ended);
        Some((pgid as i32, (!ended).then_some(process)))
    }

    /// The processes that live, and the numbers of those that have ended.
    pub fn group(pgid: i32) -> io::Result<(Vec<Process>, Vec<i32>)> {
        let (mut living, mut ended) = (vec![], vec![]);
        for entry in fs::read_dir("/proc")? {
            let Some(pid) = entry?.file_name().to_str().and_then(|n| n.parse().ok()) else {
                continue;
            };
            match look(pid) {
                Some((of, Some(process))) if of == pgid => living.push(process),
                Some((of, None)) if of == pgid => ended.push(pid),
                _ => (),
            }
        }
        Ok((living, ended))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    use std::process::{Command, Output};

    /// A directory of its own for a test, removed at the end.
    struct Dir(PathBuf);

    impl Dir {
        fn new(name: &str) -> Dir {
            let dir = std::env::temp_dir().join(format!("{name}-{}", std::process::id()));
            fs::create_dir_all(&dir).unwrap();
            Dir(dir)
        }
    }

    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn at(secs: u64) -> SystemTime {
        SystemTime::UNIX_EPOCH + Duration::from_secs(secs)
    }

    fn record(pgid: i32, group: &str, worker: &str, time: u64) -> Record {
        Record {
            pgid,
            group: group.into(),
            worker: worker.into(),
            time: at(time),
            start: time,
        }
    }

    fn process(pid: i32, family: u64, start: u64) -> Process {
        Process {
            pid,
            family: Some(family),
            start: Some(start),
            ending: false,
        }
    }

    /// One try. True if the first process of the job was there.
    fn end(record: &Record, family: Family, hold: bool, deadline: Instant) -> Result<bool, Stays> {
        let mut job = Job::new(record, hold);
        super::end(&mut job, family, deadline);
        job.stays.map_or(Ok(job.first), Err)
    }

    /// Each try is what one command does after a crash.
    #[test]
    fn a_process_that_cannot_be_ended_is_named_in_every_try() {
        // The process that starts it is not the first one of the job, and in another group.
        let script = "set -m; (set -m; sleep 60 & echo $! >'NOTE'; wait; true) & wait; true";
        assert_named_in_every_try("live", script, false);
    }

    /// It is found by a process whose parent is gone, and that one by the leader of its group, which has ended. If
    /// what has started the leader were ended, both would be lost, and the next job would start beside them.
    #[test]
    fn a_process_that_cannot_be_ended_is_found_by_a_leader_that_has_ended() {
        let script = "start() { set -m; sleep 60 & echo $! >'NOTE'; wait; true; }
                      lead() { set +m; start & sleep 0.5; }
                      set -m; (set -m; lead & exec sleep 60) & wait; true";
        assert_named_in_every_try("ended", script, true);
    }

    /// `script` notes the process that cannot be ended. Its parent is in a group whose leader has
    /// ended or lives.
    fn assert_named_in_every_try(name: &str, script: &str, leader_ended: bool) {
        use std::os::unix::process::CommandExt;
        let dir = Dir::new(&format!("qrun-refuses-{name}"));
        fs::create_dir_all(&dir.0).unwrap();
        let note = dir.0.join("pid");
        let script = script.replace("NOTE", &note.display().to_string());
        let mut job = Command::new("bash");
        let mut job = job.args(["-c", &script]).process_group(0).spawn().unwrap();
        let limit = Instant::now() + Duration::from_secs(10);
        let read = || fs::read_to_string(&note).ok()?.trim().parse::<i32>().ok();
        let (pid, by) = loop {
            let found = read().and_then(|pid| Some((pid, tree::look(tree::look(pid)?.parent)?)));
            let state = |p: &tree::Process| tree::look(p.group).map(|l| l.state);
            match found {
                Some((pid, by)) if (state(&by) == Some(tree::State::Ended)) == leader_ended => {
                    break (pid, by)
                }
                _ => assert!(Instant::now() < limit, "not started"),
            }
            std::thread::sleep(POLL);
        };
        let family = Family::own();
        let record = Record {
            start: u64::MAX,
            ..record(job.id() as i32, "g", "0", 50)
        };
        let lives = || tree::look(pid).is_some_and(|p| p.state != tree::State::Ended);
        let end = |ms| {
            end(
                &record,
                family,
                true,
                Instant::now() + Duration::from_millis(ms),
            )
        };

        tree::REFUSES.set(pid);
        let tries = [(); 2].map(|_| (end(200), lives()));
        tree::REFUSES.set(0);
        let last = (end(5000), lives());
        let _ = job.kill();
        job.wait().unwrap();

        for (result, lives) in tries {
            let line = result.unwrap_err().blocks();
            assert!(
                line.starts_with(&format!("cannot end process {pid}, ")),
                "{line}"
            );
            assert!(lives);
        }
        assert_eq!(last, (Ok(true), false));
        // It was stopped, and then ended.
        let after = tree::look(by.pid).filter(|now| now.start == by.start);
        assert!(after.is_none_or(|now| now.state == tree::State::Ended));
    }

    /// After a crash, with a process of another user that `/proc` hides: below `timeout`, or alone in its group. Its
    /// group is named by every command until the user has ended it, and all of the job stays, stopped.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_hidden_process_outside_the_group_of_the_job_is_named_by_its_group() {
        use std::os::unix::process::CommandExt;
        for (name, script) in [
            (
                "below",
                "set -m; (set +m; sleep 60 & echo $! >'NOTE'; wait; true) & wait; true",
            ),
            ("alone", "set -m; sleep 60 & echo $! >'NOTE'; wait; true"),
        ] {
            let dir = Dir::new(&format!("qrun-hidden-{name}"));
            let note = dir.0.join("pid");
            let script = script.replace("NOTE", &note.display().to_string());
            let mut job = Command::new("bash");
            let mut job = job.args(["-c", &script]).process_group(0).spawn().unwrap();
            let limit = Instant::now() + Duration::from_secs(10);
            let read = || fs::read_to_string(&note).ok()?.trim().parse::<i32>().ok();
            let hidden = loop {
                match read().and_then(tree::look) {
                    Some(p) => break p,
                    None => assert!(Instant::now() < limit, "not started"),
                }
                std::thread::sleep(POLL);
            };
            let pgid = job.id() as i32;
            let record = Record {
                start: u64::MAX,
                ..record(pgid, "g", "0", 50)
            };
            let family = Family::own();
            let end = |time| end(&record, family, true, Instant::now() + time);

            tree::HIDES.set(hidden.pid);
            let tries = [(); 2].map(|_| (end(Duration::from_millis(200)), lives(pgid)));
            // What the line says. Its exit code stays with its parent, which is stopped, and hides like the process did.
            // SAFETY: no pointers, and its leader has not been waited for, so the number is that of its group.
            let still = unsafe { libc::kill(-hidden.group, libc::SIGKILL) } == 0;
            let last = end(END_LIMIT);
            tree::HIDES.set(0);
            let after = (lives(hidden.pid), lives(pgid));
            let _ = job.kill();
            job.wait().unwrap();

            assert_ne!(hidden.group, pgid);
            assert_eq!(hidden.group == hidden.pid, name == "alone");
            let named = (Err(Stays::Hidden(hidden.group)), true);
            assert_eq!(tries, [named; 2], "{name}");
            assert!(still, "{name}");
            assert_eq!((last, after), (Ok(true), (false, false)), "{name}");
        }
    }

    /// What a job in `dir` has left whose first process has ended: its process group, and a `sleep` in it.
    fn left_by_a_job(dir: &Path) -> (i32, i32) {
        use std::os::unix::process::CommandExt;
        let mut job = Command::new("sh");
        let job = job.args(["-c", "sleep 60 >/dev/null 2>&1 & echo $!"]);
        let o = job.process_group(0).output().unwrap();
        let pid = String::from_utf8(o.stdout).unwrap().trim().parse().unwrap();
        let pgid = tree::look(pid).unwrap().group;
        assert_ne!(pid, pgid);
        fs::write(dir.join(pgid.to_string()), "\n0 g").unwrap();
        (pgid, pid)
    }

    fn lives(pid: i32) -> bool {
        tree::look(pid).is_some_and(|p| p.state != tree::State::Ended)
    }

    /// The process acts as one of another user. It is seen through the whole time limit once, and never again.
    #[test]
    fn what_cannot_be_ended_of_a_finished_job_is_given_up() {
        use std::os::unix::process::CommandExt;
        let dir = Dir::new("qrun-unit-left");
        let mut running = Command::new("sleep");
        let mut running = running.arg("60").process_group(0).spawn().unwrap();
        fs::write(dir.0.join(running.id().to_string()), "\n1 g").unwrap();
        let (pgid, pid) = left_by_a_job(&dir.0);
        let noted = std::cell::Cell::new(0);
        let note = || {
            assert!(lives(pid));
            noted.set(noted.get() + 1);
        };
        let left = || {
            let all = records(&dir.0).unwrap().into_iter();
            all.map(|r| r.pgid).collect::<Vec<_>>()
        };

        tree::REFUSES.set(pid);
        end_left(&dir.0, note, |_| true);
        let given_up = (lives(pid), left(), noted.get());
        end_left(&dir.0, note, |_| true);
        tree::REFUSES.set(0);
        let again = (lives(pid), noted.get());
        // Now it can be ended. The queue was not saved, so the record stays.
        fs::write(dir.0.join(pgid.to_string()), "\n0 g").unwrap();
        end_left(&dir.0, note, |_| false);
        let ended = (lives(pid), left().len(), noted.get());
        let beside = running.try_wait().unwrap();
        running.kill().unwrap();
        running.wait().unwrap();

        assert_eq!(given_up, (true, vec![running.id() as i32], 1));
        assert_eq!(again, (true, 1));
        assert_eq!(ended, (false, 2, 2));
        assert_eq!(beside, None);
    }

    /// A program that does not get beyond its start until this is dropped: the system opens a FIFO for it, which nobody
    /// writes to. Meanwhile `sysctl` lists the processes for nobody on this machine, so not for long.
    #[cfg(target_os = "macos")]
    struct SlowStart {
        starts_it: i32,
        pid: i32,
    }

    #[cfg(target_os = "macos")]
    impl SlowStart {
        fn new(dir: &Path) -> SlowStart {
            use std::os::unix::ffi::OsStrExt;
            let fifo = std::ffi::CString::new(dir.join("fifo").as_os_str().as_bytes()).unwrap();
            let program = c"/usr/bin/true".as_ptr();
            let args = [program.cast_mut(), std::ptr::null_mut()];
            // SAFETY: the pointers are to locals, and the new process makes only calls to the system and ends without
            // coming back.
            let starts_it = unsafe {
                assert_eq!(libc::mkfifo(fifo.as_ptr(), 0o600), 0);
                let mut open = std::mem::zeroed();
                libc::posix_spawn_file_actions_init(&mut open);
                libc::posix_spawn_file_actions_addopen(&mut open, 0, fifo.as_ptr(), 0, 0);
                let forked = libc::fork();
                if forked == 0 {
                    // It would keep the pipes of other tests open.
                    for file in 3..libc::getdtablesize().min(10240) {
                        libc::close(file);
                    }
                    libc::setpgid(0, 0);
                    // Also if the test is killed.
                    libc::alarm(60);
                    let (mut pid, none) = (0, std::ptr::null());
                    let env = args[1..].as_ptr();
                    libc::posix_spawn(&mut pid, program, &open, none, args.as_ptr(), env);
                    libc::_exit(0);
                }
                libc::posix_spawn_file_actions_destroy(&mut open);
                forked
            };
            assert!(starts_it > 0);
            // SAFETY: our child. One of the two is first.
            unsafe { libc::setpgid(starts_it, starts_it) };
            let mut slow = SlowStart { starts_it, pid: 0 };
            let limit = Instant::now() + Duration::from_secs(30);
            while slow.pid == 0 {
                assert!(Instant::now() < limit, "nothing is started");
                std::thread::sleep(POLL);
                // <sys/proc_info.h>
                const PROC_PPID_ONLY: u32 = 6;
                let to = (&raw mut slow.pid).cast();
                // SAFETY: the buffer is a field of the given size.
                unsafe { libc::proc_listpids(PROC_PPID_ONLY, starts_it as u32, to, 4) };
            }
            slow
        }
    }

    #[cfg(target_os = "macos")]
    impl Drop for SlowStart {
        fn drop(&mut self) {
            // SAFETY: our child, which has not been waited for.
            unsafe {
                libc::kill(self.starts_it, libc::SIGKILL);
                libc::waitpid(self.starts_it, std::ptr::null_mut(), 0);
            }
        }
    }

    /// The daemon holds pueue's lock while it does this, so it would answer nobody.
    #[cfg(target_os = "macos")]
    #[test]
    fn what_a_job_has_left_is_ended_while_another_program_is_slow_to_start() {
        let dir = Dir::new("qrun-unit-slow-start");
        let place = dir.0.join("jobs");
        fs::create_dir(&place).unwrap();
        let (_, left) = left_by_a_job(&place);
        let slow = SlowStart::new(&dir.0);
        let (pid, by) = (slow.pid, slow.starts_it);
        let (to, from) = std::sync::mpsc::channel();
        let ends = std::thread::spawn(move || {
            let all = tree::all().unwrap();
            end_left(&place, || (), |_| true);
            let _ = to.send((all, lives(left)));
        });
        // Without a limit it would be as long as the other program takes.
        let done = from.recv_timeout(Duration::from_secs(10));
        drop(slow);
        ends.join().unwrap();

        let (all, left_lives) = done.expect("it waits for the other program");
        assert!(!left_lives);
        // It is in the list as well: it could be a part of the job.
        let found = all.iter().find(|p| p.pid == pid).map(|p| p.parent);
        assert_eq!(found, Some(by));
    }

    /// The program is one of the job itself, and macOS holds up each signal to it as well.
    #[cfg(target_os = "macos")]
    #[test]
    fn a_job_that_is_slow_to_start_a_program_is_ended_in_time() {
        let dir = Dir::new("qrun-unit-slow-job");
        let slow = SlowStart::new(&dir.0);
        let (pid, pgid) = (slow.pid, slow.starts_it);
        let (to, from) = std::sync::mpsc::channel();
        let ends = std::thread::spawn(move || {
            let record = Record {
                start: u64::MAX,
                ..record(pgid, "g", "0", 50)
            };
            let family = Family::own();
            let limit = Instant::now() + Duration::from_millis(300);
            let _ = to.send(super::end(&mut Job::new(&record, false), family, limit));
        });
        let done = from.recv_timeout(Duration::from_secs(10));
        let limit = Instant::now() + Duration::from_secs(10);
        while lives(pid) && Instant::now() < limit {
            std::thread::sleep(POLL);
        }
        let ended = !lives(pid);
        drop(slow);
        ends.join().unwrap();

        assert!(done.is_ok(), "it waits for the program");
        assert!(ended);
    }

    /// The signal is sent as the time is up: nobody knows yet what comes of it.
    #[test]
    fn what_was_ended_at_the_last_moment_is_not_said_to_stay() {
        let dir = Dir::new("qrun-unit-last-moment");
        let (pgid, pid) = left_by_a_job(&dir.0);
        let record = &records(&dir.0).unwrap()[0];
        let family = Family::own();
        let mut jobs = [Job::new(record, false)];
        super::end(&mut jobs[0], family, Instant::now());
        let late = jobs[0].stays;
        let stay = still_there(late.into_iter().collect(), Duration::from_secs(60));

        assert_eq!(late, Some(Stays::Group(pgid)));
        assert_eq!((stay, lives(pid)), (vec![], false));
    }

    /// It is not named in the log, but the next job waits for it as long as there is time.
    #[test]
    fn what_is_ending_at_the_last_moment_is_waited_for() {
        let dir = Dir::new("qrun-unit-ending-last");
        let (pgid, pid) = left_by_a_job(&dir.0);
        let limit = Duration::from_millis(100);
        tree::HANGS.set(pid);
        let begin = Instant::now();
        let stay = still_there(vec![Stays::Group(pgid)], limit);
        let took = begin.elapsed();
        tree::HANGS.set(0);
        tree::signal(&tree::look(pid).unwrap(), libc::SIGKILL);

        assert_eq!(stay, []);
        assert!(took >= limit, "{took:?}");
    }

    /// After a crash, the next daemon does this for a job that had ended before.
    #[test]
    fn the_next_daemon_looks_again_too() {
        let dir = Dir::new("qrun-unit-last-moment-crash");
        let (_, pid) = left_by_a_job(&dir.0);
        let family = Family::own();
        let left = Left {
            records: records(&dir.0).unwrap(),
            family: Some(family),
            ..Left::default()
        };
        let mut jobs = [Job::new(&left.records[0], false)];
        let stays = left.what_stays(&mut jobs, Instant::now(), Duration::from_secs(60));

        assert_eq!((stays, lives(pid)), ((None, vec![]), false));
    }

    /// One process of the group acts as one of another user. The others are ended all the same.
    #[test]
    fn the_job_of_a_process_that_cannot_be_ended_is_ended() {
        use std::os::unix::process::CommandExt;
        // What a finished job has left, and a job after a crash.
        for (hold, script) in [
            (
                false,
                "sleep 60 >&- 2>&- & echo $!; sleep 60 >&- 2>&- & echo $!",
            ),
            (
                true,
                "sleep 60 >&- 2>&- & echo $!; sleep 60 >&- 2>&- & echo $!; exec >&-; wait",
            ),
        ] {
            let mut job = Command::new("sh");
            let job = job.args(["-c", script]).process_group(0);
            let mut job = job.stdout(std::process::Stdio::piped()).spawn().unwrap();
            let pgid = job.id() as i32;
            let text = io::read_to_string(job.stdout.take().unwrap()).unwrap();
            let pids: Vec<i32> = text.lines().map(|l| l.parse().unwrap()).collect();
            if !hold {
                job.wait().unwrap();
            }
            let record = Record {
                start: u64::MAX,
                ..record(pgid, "g", "0", 50)
            };
            let family = Family::own();

            tree::REFUSES.set(pids[0]);
            let limit = Instant::now() + Duration::from_secs(1);
            let result = end(&record, family, hold, limit);
            tree::REFUSES.set(0);
            // It has its SIGKILL.
            let soon = Instant::now() + Duration::from_secs(10);
            while lives(pids[1]) && Instant::now() < soon {
                std::thread::sleep(POLL);
            }
            let after = [pids[0], pids[1]].map(lives);
            let last = end(&record, family, hold, Instant::now() + END_LIMIT);
            let _ = job.kill();
            let _ = job.wait();

            assert_eq!(result, Err(Stays::Group(pgid)), "{hold}");
            assert_eq!(after, [true, false], "{hold}");
            assert!(last.is_ok() && !lives(pids[0]), "{hold} {last:?}");
        }
    }

    /// After a crash. The process of the first job hangs while it ends, which `HANGS` says of it. It is waited for
    /// in the time that is left as well: the next job could meet its port.
    #[test]
    fn a_job_that_hangs_leaves_the_others_their_time() {
        let limit = 2 * END_LIMIT;
        let (pids, result, after, took) = settle_two("hangs", &tree::HANGS, limit);
        assert_eq!(result, Ok(()), "{pids:?}");
        assert_eq!(after, [true, false]);
        assert!(took >= limit, "{took:?}");
    }

    /// After a crash. The first job cannot be ended, so no job starts, but the other one is ended in this try.
    #[test]
    fn a_job_that_cannot_be_ended_leaves_the_others_their_time() {
        let (pids, result, after, _) = settle_two("stays", &tree::REFUSES, 2 * END_LIMIT);
        let line = result.unwrap_err();
        let start = format!("cannot end process group {}, ", pids[0]);
        assert!(line.starts_with(&start), "{line}");
        assert_eq!(after, [true, false]);
    }

    /// What the next daemon does with two jobs that were running, the first of which acts as `acts` says: their
    /// processes, what `settle` returns, which of them live then, and how long it took.
    fn settle_two(
        name: &str,
        acts: &'static std::thread::LocalKey<std::cell::Cell<i32>>,
        limit: Duration,
    ) -> ([i32; 2], Result<(), String>, [bool; 2], Duration) {
        use std::os::unix::process::CommandExt;
        let dir = Dir::new(&format!("qrun-unit-{name}"));
        let mut jobs = [(); 2].map(|_| {
            let mut job = Command::new("sleep");
            job.arg("60").process_group(0).spawn().unwrap()
        });
        let pids = [0, 1].map(|n: usize| jobs[n].id() as i32);
        let of = |n: usize, group: &str| Record {
            start: u64::MAX,
            ..record(pids[n], group, "0", 20)
        };
        let left = Left {
            records: vec![of(0, "a"), of(1, "b")],
            results: BTreeMap::new(),
            family: Some(Family::own()),
            away: None,
        };
        let now = Local::now();
        let running = TaskStatus::Running {
            enqueued_at: now,
            start: now,
        };
        let tasks = state(vec![(running.clone(), "a", "0"), (running, "b", "0")]);
        let path = dir.0.join("state.json");
        fs::write(&path, serde_json::to_vec(&tasks).unwrap()).unwrap();
        // The records are older than the file, so both are found by their tasks, in this order.
        acts.set(pids[0]);
        let begin = Instant::now();
        let result = left.settle(true, &path, begin + limit);
        let took = begin.elapsed();
        acts.set(0);
        let after = pids.map(lives);
        for job in &mut jobs {
            let _ = job.kill();
            job.wait().unwrap();
        }
        (pids, result, after, took)
    }

    /// Of two finished jobs, what the first one has left hangs while it ends. It is waited for in the time that the
    /// other one did not need, too.
    #[test]
    fn what_hangs_while_it_ends_is_waited_for_in_all_of_the_time() {
        let dir = Dir::new("qrun-unit-left-hangs");
        let mut left = [(); 2].map(|_| left_by_a_job(&dir.0));
        // In the order in which they are gone through.
        let first = records(&dir.0).unwrap()[0].pgid;
        left.sort_by_key(|(pgid, _)| *pgid != first);
        let pids = left.map(|(_, pid)| pid);

        tree::HANGS.set(pids[0]);
        let begin = Instant::now();
        end_left(&dir.0, || (), |_| true);
        let took = begin.elapsed();
        tree::HANGS.set(0);
        let after = pids.map(lives);
        tree::signal(&tree::look(pids[0]).unwrap(), libc::SIGKILL);

        assert_eq!(after, [true, false]);
        assert!(took >= END_LIMIT, "{took:?}");
    }

    /// Two jobs that ended together, as `end` sees them. The one that cannot be ended takes only its share, and then
    /// what the other one did not need, as often as there is time.
    #[test]
    fn jobs_that_end_together_share_the_time() {
        let (a, b) = (record(100, "g", "0", 1), record(200, "g", "1", 1));
        let mut jobs = [&a, &b].map(|r| Job::new(r, false));
        let tries = std::cell::RefCell::new(vec![]);
        // Nothing here waits for a deadline, so the test does not either.
        let limit = Duration::from_secs(3600);
        let begin = Instant::now();
        end_all(&mut jobs, begin + limit, |job, deadline| {
            let mut tries = tries.borrow_mut();
            tries.push((job.record.pgid, deadline - begin));
            job.record.pgid == 200 || tries.len() == 4
        });
        let tries = tries.into_inner();
        let pgids: Vec<i32> = tries.iter().map(|t| t.0).collect();
        assert_eq!(pgids, [100, 200, 100, 100]);
        assert!(tries[0].1 < limit * 3 / 4, "{tries:?}");
        assert!(tries[1..].iter().all(|t| t.1 == limit), "{tries:?}");
        // Each one is tried once, also when the time is up.
        let tries = std::cell::Cell::new(0);
        end_all(&mut jobs, begin, |_, _| {
            tries.set(tries.get() + 1);
            false
        });
        assert_eq!(tries.get(), 2);
        // With no time left there is no share either.
        let now = Instant::now();
        assert!(share(now, 3) >= now && share(now, 3) <= Instant::now());
    }

    /// The share of a job is over at once: it cannot be ended then, or hangs while it ends. The next try goes on with it.
    #[test]
    fn a_job_that_was_late_is_tried_again() {
        use std::os::unix::process::CommandExt;
        let family = Family::own();
        for (acts, was_there) in [(&tree::REFUSES, true), (&tree::HANGS, false)] {
            let mut child = Command::new("sleep");
            let child = child.arg("60").process_group(0).spawn().unwrap();
            let record = Record {
                start: u64::MAX,
                ..record(child.id() as i32, "g", "0", 50)
            };
            let child = std::cell::RefCell::new(child);
            let tries = std::cell::Cell::new(0);
            let mut jobs = [Job::new(&record, true)];
            acts.set(record.pgid);
            let limit = Instant::now() + Duration::from_secs(60);
            end_all(&mut jobs, limit, |job, deadline| {
                tries.set(tries.get() + 1);
                if tries.get() == 1 {
                    return super::end(job, family, Instant::now());
                }
                acts.set(0);
                child.borrow_mut().kill().unwrap();
                child.borrow_mut().wait().unwrap();
                super::end(job, family, deadline)
            });
            acts.set(0);
            let _ = child.borrow_mut().kill();
            let _ = child.borrow_mut().wait();

            assert_eq!(tries.get(), 2, "{was_there}");
            assert_eq!((jobs[0].first, jobs[0].stays), (was_there, None));
        }
    }

    /// The daemon died while it was ending what the job had left, or before that. Only if it is known that the
    /// job had ended does the next daemon go on without it.
    #[test]
    fn only_a_job_that_may_still_run_holds_up_the_next_daemon() {
        let now = Local::now();
        let running = TaskStatus::Running {
            enqueued_at: now,
            start: now,
        };
        let done = TaskStatus::Done {
            enqueued_at: now,
            start: now,
            end: now,
            result: TaskResult::Success,
        };
        let noted = Ended {
            result: TaskResult::Failed(3),
            time: at(31),
        };
        let cases = [
            (running.clone(), None, None),
            (running, Some(noted), Some("Failed(3)")),
            (done, None, Some("Success")),
        ];
        for (status, result, settled) in cases {
            let dir = Dir::new("qrun-unit-hold");
            let (pgid, pid) = left_by_a_job(&dir.0);
            let left = Left {
                records: vec![Record {
                    start: u64::MAX,
                    ..record(pgid, "a", "0", 20)
                }],
                results: result.map(|r| (0, r)).into_iter().collect(),
                family: Some(Family::own()),
                away: None,
            };
            let path = dir.0.join("state.json");
            let tasks = state(vec![(status, "a", "0")]);
            fs::write(&path, serde_json::to_vec(&tasks).unwrap()).unwrap();
            let file = fs::File::options().write(true).open(&path).unwrap();
            file.set_modified(at(30)).unwrap();

            tree::REFUSES.set(pid);
            let first = left.settle(true, &path, Instant::now());
            tree::REFUSES.set(0);
            let kept = lives(pid);
            let (after, _) = saved_state(&path).unwrap();
            let last = left.settle(true, &path, Instant::now() + END_LIMIT);

            assert!(kept);
            match settled {
                Some(result) => {
                    assert_eq!(first, Ok(()));
                    let TaskStatus::Done { result: known, .. } = &after.tasks[&0].status else {
                        panic!("{after:?}");
                    };
                    assert_eq!(format!("{known:?}"), result);
                }
                None => {
                    let line = first.unwrap_err();
                    let start =
                        format!("cannot end process group {pgid}, a job of a daemon that died; ");
                    assert!(line.starts_with(&start), "{line}");
                    assert!(is_running(&after.tasks[&0]));
                }
            }
            assert_eq!(last, Ok(()));
            assert!(!lives(pid));
        }
    }

    #[test]
    fn the_log_names_what_a_finished_job_has_left_running() {
        let end = " a finished job has left running; the next job runs beside it\n";
        for (stays, start) in [
            (Stays::Process(7), "cannot end process 7, which"),
            (Stays::Group(8), "cannot end process group 8, which"),
            (
                Stays::Unknown(9),
                "cannot tell whether process group 9 is what",
            ),
        ] {
            assert_eq!(stays.left(), format!("{start}{end}"));
        }
    }

    #[test]
    fn only_the_processes_of_the_job_count_as_the_job() {
        let r = record(100, "g", "0", 50);
        let is = |group: &[Process]| whose(&r, Family::of(Some(7)), group);
        assert_eq!(is(&[]), Whose::Gone);
        assert_eq!(is(&[process(100, 7, 50), process(101, 7, 60)]), Whose::Job);
        // Its first process is gone.
        assert_eq!(is(&[process(101, 7, 60)]), Whose::Job);
        // Another program's.
        assert_eq!(is(&[process(100, 8, 50)]), Whose::Other);
        assert_eq!(is(&[process(101, 8, 60)]), Whose::Other);
        // The number was given out again, to a process of another job.
        assert_eq!(
            is(&[process(100, 7, 51), process(101, 7, 60)]),
            Whose::Other
        );
        // A program that is not the job's has joined its group.
        assert_eq!(
            is(&[process(100, 7, 50), process(101, 8, 60)]),
            Whose::Unknown
        );
    }

    #[test]
    fn a_process_that_is_ending_does_not_say_whose_the_group_is() {
        let r = record(100, "g", "0", 50);
        let is = |group: &[Process]| whose(&r, Family::of(Some(7)), group);
        let ending = |pid, start| Process {
            family: None,
            ending: true,
            ..process(pid, 7, start)
        };
        assert_eq!(is(&[ending(100, 50), ending(101, 60)]), Whose::Ending);
        assert_eq!(is(&[ending(100, 50), process(101, 7, 60)]), Whose::Job);
        assert_eq!(is(&[ending(101, 60), process(102, 8, 60)]), Whose::Other);
        // The number was given out again.
        assert_eq!(is(&[ending(100, 51)]), Whose::Other);
    }

    /// `proc_pidinfo` finds it no more as soon as it begins to end, but it still holds its files then.
    #[cfg(target_os = "macos")]
    #[test]
    fn a_process_that_is_ending_is_waited_for() {
        use std::os::unix::process::CommandExt;
        let family = Family::own();
        let has_ended = |pid| tree::look(pid).is_some_and(|p| p.state == tree::State::Ended);
        // In each round it is only very likely that the process is seen in this state.
        for round in 0..20 {
            let mut child = Command::new("sleep");
            let mut child = child.arg("60").process_group(0).spawn().unwrap();
            let pid = child.id() as i32;
            let record = Record {
                start: u64::MAX,
                ..record(pid, "g", "0", 50)
            };
            child.kill().unwrap();
            while group(pid).unwrap().iter().any(|p| !p.ending) {}
            // Not waited for, so it stays as a zombie.
            let is_gone = group(pid).unwrap().is_empty();
            let ended = has_ended(pid);
            let result = end(&record, family, false, Instant::now() + END_LIMIT);
            let ended_after = has_ended(pid);
            child.wait().unwrap();

            assert!(!is_gone || ended, "round {round}");
            assert_eq!(result, Ok(false), "round {round}");
            assert!(ended_after, "round {round}");
        }
    }

    #[test]
    fn a_group_that_cannot_be_read_is_not_the_job() {
        let r = record(100, "g", "0", 50);
        let job = process(100, 7, 50);
        let without = |family, start| Process {
            pid: 101,
            family,
            start,
            ending: false,
        };
        for unread in [
            without(None, None),
            without(None, Some(60)),
            without(Some(7), None),
            without(Some(8), None),
        ] {
            assert_eq!(
                whose(&r, Family::of(Some(7)), &[job.clone(), unread.clone()]),
                Whose::Unknown,
                "{unread:?}"
            );
        }
        let first = Process {
            pid: 100,
            ..without(Some(7), None)
        };
        assert_eq!(whose(&r, Family::of(Some(7)), &[first]), Whose::Unknown);
        // It is not known what to look for.
        assert_eq!(whose(&r, Family::of(None), &[job]), Whose::Unknown);
        assert_eq!(
            whose(&r, Family::of(None), &[process(100, 7, 51)]),
            Whose::Other
        );
    }

    /// launchd stands for another user's process in the group of a job. Nothing is sent to it.
    #[cfg(target_os = "macos")]
    #[test]
    fn a_process_of_another_user_is_known_by_its_family_and_start() {
        let launchd = platform::process(1).unwrap();
        let start = tree::started(1).unwrap();
        assert!(launchd.family.is_some() && !launchd.ending);
        assert_eq!(launchd.start, Some(start));
        let r = record(100, "g", "0", start);
        let family = launchd.family.unwrap();
        let is = |family| {
            whose(
                &r,
                Family::of(Some(family)),
                &[launchd.clone(), process(100, family, start)],
            )
        };
        assert_eq!(is(family), Whose::Job);
        assert_eq!(is(family + 1), Whose::Unknown);
        // Of one of our own both calls tell the same.
        let own = platform::process(std::process::id() as i32).unwrap();
        assert!(own.start.is_some());
        assert_eq!(own.start, tree::started(own.pid));
    }

    /// A process that has ended by the time it is looked at may have started another one after the list was made.
    #[test]
    fn a_group_is_empty_only_if_a_second_list_shows_nothing_new() {
        type List = (Vec<i32>, Vec<i32>);
        let found = |lists: &[List], exists: bool| {
            let mut lists = lists.iter();
            let next = || {
                let (living, ended) = lists.next().expect("one list too many").clone();
                let living = living.into_iter().map(|pid| process(pid, 7, 60));
                Ok((living.collect(), ended))
            };
            let found = list_again(next, || exists).ok()?;
            Some(found.iter().map(|p| p.pid).collect::<Vec<i32>>())
        };
        let ended = |pids: &[i32]| (vec![], pids.to_vec());
        assert_eq!(found(&[(vec![5], vec![6])], true), Some(vec![5]));
        assert_eq!(found(&[ended(&[])], false), Some(vec![]));
        assert_eq!(
            found(&[ended(&[5]), (vec![6], vec![5])], true),
            Some(vec![6])
        );
        assert_eq!(found(&[ended(&[5]), ended(&[])], false), Some(vec![]));
        // One whose exit code nobody has read stays in the list.
        assert_eq!(found(&[ended(&[5]), ended(&[5])], true), Some(vec![]));
        let two_more = [ended(&[5]), ended(&[5, 6]), (vec![7], vec![5])];
        assert_eq!(found(&two_more, true), Some(vec![7]));
        // Something is there, but not in the list.
        assert_eq!(found(&[ended(&[])], true), None);
        let new_each_time: Vec<List> = (0..10).map(|n| ended(&[n + 5])).collect();
        assert_eq!(found(&new_each_time, true), None);
    }

    /// No signal is sent here: the numbers are refused before that.
    #[test]
    fn no_record_names_a_group_that_must_not_be_ended() {
        let dir = Dir::new("qrun-unit-names");
        // SAFETY: no pointers.
        let own = unsafe { libc::getpgrp() };
        for pgid in [0, 1, -1, -2, i32::MIN, own] {
            assert!(!may_end(pgid), "{pgid}");
            let r = record(pgid, "g", "0", 50);
            assert_eq!(
                whose(&r, Family::of(Some(7)), &[process(pgid, 7, 50)]),
                Whose::Other
            );
            let path = dir.0.join(pgid.to_string());
            fs::write(&path, "\n0 g").unwrap();
            assert_eq!(Record::read(&path).unwrap(), None, "{pgid}");
        }
        assert_eq!(records(&dir.0).unwrap(), []);
        for pgid in [0, 1, -1, i32::MIN] {
            assert!(group(pgid).is_err(), "{pgid}");
        }
        assert!(may_end(own + 1));
    }

    #[test]
    fn a_record_that_cannot_be_read_is_an_error() {
        let dir = Dir::new("qrun-unit-unread");
        // A directory in the place of the file.
        fs::create_dir(dir.0.join("12345678")).unwrap();
        assert!(records(&dir.0).is_err());
    }

    fn boot(start: Option<&str>, space: Option<&str>) -> Boot {
        Boot {
            start: start.map(Into::into),
            space: space.map(Into::into),
            from_inside: false,
        }
    }

    const UUID: &str = "0ad97ffa-946e-4cc8-a18e-c847056695d6";

    /// The jobs of a daemon whose directory is not known would go on beside those of the next one.
    #[test]
    fn a_daemon_knows_every_name_that_a_daemon_can_give() {
        let (start, space) = (format!("{UUID}-12"), format!("{UUID}-4026531836"));
        let (start, space, uuid) = (Some(&*start), Some(&*space), Some(UUID));
        // As they stand on the disk: macOS, Linux, and Linux before 2026-12-29.
        for (boot, family, name) in [
            (boot(uuid, None), Some(7), format!("{UUID}.7.34")),
            (boot(uuid, None), None, format!("{UUID}.unknown.34")),
            (
                boot(start, space),
                Some(7),
                format!("{UUID}-12.7.{UUID}-4026531836.34"),
            ),
            (
                boot(None, space),
                None,
                format!("unknown.unknown.{UUID}-4026531836.34"),
            ),
            (boot(start, None), Some(7), format!("{UUID}-12.7.34")),
            (boot(start, None), None, format!("{UUID}-12.unknown.34")),
            (boot(None, None), Some(7), "unknown.7.34".into()),
            (boot(None, None), None, "unknown.unknown.34".into()),
            // The first qrun, of 2026-12-24, where Linux did not let it read something.
            (boot(Some("-0"), None), Some(7), "-0.7.34".into()),
            (
                boot(uuid, None),
                Some(u64::MAX),
                format!("{UUID}.18446744073709551615.34"),
            ),
        ] {
            let mut given = boot.dir_name(family, 34);
            for (ended, name) in [(false, name.clone()), (true, name + ".ended")] {
                given.ended = ended;
                assert_eq!(given.to_string(), name);
                assert_eq!(DirName::read(&name), Some(given.clone()), "{name}");
            }
        }
        // And what this system gives.
        let now = Boot::now();
        assert_eq!(now.start, platform::boot());
        assert_eq!(now.space, platform::space());
        let family = platform::family(std::process::id() as i32);
        let given = now.dir_name(family, std::process::id());
        assert_eq!(DirName::read(&given.to_string()), Some(given));
    }

    #[test]
    fn a_name_that_no_daemon_gives_is_somebody_elses() {
        for name in [
            "",
            "parser",
            "1.2.3",
            "release-1.2.3",
            "1.2.3.4",
            "old.ended",
            ".ended",
            UUID,
            &format!("{UUID}.7"),
            &format!("{UUID}.7.34.bak"),
            &format!("{UUID}.7.34.ended.ended"),
            &format!("{UUID}.7.34.unknown"),
            &format!("{UUID}.7.unknown.34"),
            &format!("{UUID}.7.{UUID}.34"),
            &format!("{UUID}.7.x"),
            &format!("{UUID}.7."),
            &format!("{UUID}.+7.34"),
            &format!("{UUID}.7.034"),
            &format!("{UUID}-.7.34"),
            &format!("{UUID}12.7.34"),
            &format!("{}.7.34", &UUID[1..]),
            &format!("{}.7.34", UUID.replace('-', "0")),
            "Unknown.7.34",
            "ä23456789012345678901234567890123456.7.34",
        ] {
            assert_eq!(DirName::read(name), None, "{name}");
        }
    }

    #[test]
    fn nothing_is_known_of_a_daemon_whose_boot_is_not() {
        let family = |old: Option<&str>, number, now: Option<&str>| {
            let name = boot(old, None).dir_name(number, 1);
            let family = family_of(&name, &boot(now, None), || panic!("nothing to be sure of"));
            family
                .inspect(|f| assert_eq!(f.view, View::Same))
                .map(|f| f.number)
        };
        let (a, b) = (Some("a"), Some("b"));
        assert_eq!(family(a, Some(7), a), Some(Some(7)));
        assert_eq!(family(a, Some(7), b), None);
        assert_eq!(family(a, None, a), Some(None));
        for now in [a, None] {
            assert_eq!(family(None, Some(7), now), Some(None));
        }
        assert_eq!(family(a, Some(7), None), Some(None));
    }

    /// `hidepid` can hide the first mark from one process and show it to another one of the same user.
    #[test]
    fn a_hidden_boot_is_known_by_its_pid_namespace() {
        const MACHINE: &str = "m-4026531836";
        type Marks<'a> = (Option<&'a str>, Option<&'a str>);
        let family = |old: Marks, now: Marks, older| {
            let name = boot(old.0, old.1).dir_name(Some(7), 1);
            family_of(&name, &boot(now.0, now.1), || older)
        };
        let known = Some(Family::of(Some(7)));
        let unknown = Some(Family::of(None));
        // Who is somebody else can still be told.
        let other = Some(Family {
            number: Some(7),
            view: View::Other,
        });
        for (old, now) in [(None, None), (Some("a"), None), (None, Some("a"))] {
            // On the machine itself nothing more is needed.
            assert_eq!(
                family((old, Some(MACHINE)), (now, Some(MACHINE)), false),
                known
            );
            // A container can have been started again.
            assert_eq!(family((old, Some("m-5")), (now, Some("m-5")), true), known);
            assert_eq!(
                family((old, Some("m-5")), (now, Some("m-5")), false),
                unknown
            );
            // The machine was started again, or the container.
            for (space, older) in [("n-4026531836", true), ("n-5", true), ("m-5", false)] {
                assert_eq!(
                    family((old, Some(MACHINE)), (now, Some(space)), older),
                    None
                );
            }
            // `unshare --pid`: the jobs can live.
            assert_eq!(
                family((old, Some(MACHINE)), (now, Some("m-5")), true),
                other
            );
            // One of the two is of an older qrun.
            assert_eq!(family((old, None), (now, Some(MACHINE)), true), unknown);
            assert_eq!(family((old, Some(MACHINE)), (now, None), true), unknown);
        }
        // Where both can read the first mark, it decides.
        let (a, b) = (Some("a"), Some("b"));
        assert_eq!(family((a, Some("m-5")), (a, Some("m-5")), false), known);
        assert_eq!(family((a, Some("m-5")), (b, Some("m-5")), true), None);
        assert_eq!(family((a, Some("m-5")), (b, Some("m-6")), true), None);
        // Only the namespace is another one, as under `unshare --pid`: the numbers in the records do not count there.
        for older in [true, false] {
            assert_eq!(family((a, Some("m-5")), (a, Some("m-6")), older), other);
        }
        assert_eq!(family((a, None), (a, Some("m-5")), false), known);
        assert_eq!(family((a, None), (b, Some("m-5")), true), None);
    }

    /// `unshare --pid` without `--mount-proc`. With `hidepid`, `/proc` can hide all processes outside.
    #[test]
    fn a_proc_from_outside_that_hides_processes_proves_nothing() {
        let view = |old: (Option<&str>, Option<&str>), start, space| {
            let now = Boot {
                from_inside: true,
                ..boot(start, Some(space))
            };
            // No older process is seen.
            let name = boot(old.0, old.1).dir_name(Some(7), 12);
            family_of(&name, &now, || false).map(|f| f.view)
        };
        let shown = (Some("m-3"), Some("m-5"));
        for old in [shown, (None, Some("m-5"))] {
            assert_eq!(view(old, None, "m-6"), Some(View::Blind));
            // The machine was started again.
            assert_eq!(view(old, None, "n-6"), None);
            // That daemon ran in the same namespace.
            assert_eq!(view(old, None, "m-5"), Some(View::Same));
        }
        // An older qrun does not say in which one it ran.
        assert_eq!(view((None, None), None, "m-6"), Some(View::Blind));
        // Here nothing is hidden.
        assert_eq!(view(shown, Some("m-3"), "m-6"), Some(View::Inside));
        assert_eq!(view(shown, Some("m-4"), "m-6"), None);
    }

    #[test]
    fn a_job_of_another_pid_namespace_is_told_from_somebody_else() {
        let r = record(100, "g", "0", 50);
        let is = |view, group: &[Process]| {
            let number = Some(7);
            whose(&r, Family { number, view }, group)
        };
        let (job, foreign) = ([process(100, 7, 50)], [process(100, 8, 40)]);
        for view in [View::Other, View::Inside] {
            // It gets no signal: the number may be that of another one here.
            assert_eq!(is(view, &job), Whose::Unknown);
            assert_eq!(is(view, &foreign), Whose::Other);
            assert_eq!(is(view, &[]), Whose::Gone);
        }
        for group in [&job[..], &foreign, &[]] {
            assert_eq!(is(View::Blind, group), Whose::Unknown);
        }
    }

    /// A process group of somebody else can have the number of the job, and hold up the queue for ever.
    #[test]
    fn a_job_of_another_pid_namespace_counts_by_its_lock_alone() {
        let boot = |space: &str| Boot {
            start: Some("m-1".into()),
            space: Some(space.into()),
            from_inside: false,
        };
        let base = Dir::new("qrun-unit-away");
        let name = boot("m-5").dir_name(Some(7), 12);
        let dir = base.0.join("jobs").join(name.to_string());
        fs::create_dir_all(&dir).unwrap();
        fs::create_dir(base.0.join("task_logs")).unwrap();
        let read = |now: &Boot| {
            let left = Left::read(&dir, &name, now).unwrap();
            (left.family.is_some(), left.away.is_some())
        };
        // Of an older qrun: as before.
        assert_eq!(read(&boot("m-6")), (true, false));
        fs::write(dir.join("locks"), "").unwrap();
        assert_eq!(read(&boot("m-6")), (false, false));
        assert_eq!(read(&boot("m-5")), (true, false));
        // Started again, maybe with the same number for its namespace.
        let start = Some("m-2".into());
        let again = Boot {
            start,
            ..boot("m-5")
        };
        assert_eq!(read(&again), (false, false));

        let output = fs::File::create(base.0.join("task_logs/0.log")).unwrap();
        output.lock_shared().unwrap();
        assert_eq!(read(&boot("m-6")), (true, true));
        assert_eq!(read(&boot("m-5")), (true, false));
        assert_eq!(read(&again), (false, true));
        for (from_inside, stays) in [(false, Stays::Elsewhere), (true, Stays::Outside(9))] {
            let now = Boot {
                from_inside,
                ..boot("m-6")
            };
            let left = Left::read(&dir, &name, &now).unwrap();
            let record = record(9, "a", "0", 20);
            for (hold, expected) in [(true, Some(stays)), (false, None)] {
                let mut job = Job::new(&record, hold);
                left.end(&mut job, Instant::now());
                assert_eq!(job.stays, expected);
            }
            assert!(!stays.blocks().contains("kill"), "{}", stays.blocks());
        }
        assert!(!Stays::Unseen.blocks().contains("kill"));
    }

    /// `kill` with that number would end nothing in there, or somebody else.
    #[test]
    fn who_cannot_see_a_job_from_inside_a_pid_namespace_is_sent_outside() {
        let r = record(i32::MAX, "g", "0", 50);
        for (view, stays) in [
            (View::Same, None),
            (View::Other, None),
            (View::Inside, None),
            (View::Blind, Some(Stays::Outside(i32::MAX))),
        ] {
            let number = Some(7);
            let result = end(&r, Family { number, view }, true, Instant::now());
            assert_eq!(result.err(), stays, "{view:?}");
        }
        let line = Stays::Outside(9).blocks();
        assert!(line.contains("run `qrun status` outside of this namespace"));
        assert!(!line.contains("kill"), "{line}");
    }

    /// It takes the first two parts and the last one.
    #[test]
    fn an_older_qrun_reads_the_name_of_the_directory() {
        let name = |start, space| boot(start, space).dir_name(Some(7), 12).to_string();
        assert_eq!(name(Some("m-3"), None), "m-3.7.12");
        assert_eq!(name(Some("m-3"), Some("m-5")), "m-3.7.m-5.12");
        assert_eq!(name(None, Some("m-5")), "unknown.7.m-5.12");
        let unknown = boot(None, None).dir_name(None, 12).to_string();
        assert_eq!(unknown, "unknown.unknown.12");
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn only_a_process_that_is_older_than_a_job_shows_that_nothing_was_restarted() {
        let oldest = tree::all().unwrap().iter().map(|p| p.start).min().unwrap();
        let of = |starts: &[u64]| {
            let records = starts.iter().map(|start| Record {
                start: *start,
                ..record(100, "g", "0", 50)
            });
            an_older_process_lives(&records.collect::<Vec<_>>())
        };
        assert!(of(&[oldest]));
        assert!(of(&[0, oldest + 1, u64::MAX]));
        assert!(!of(&[]));
        assert!(oldest == 0 || !of(&[oldest - 1]));
        // Its start could not be read.
        assert!(!of(&[u64::MAX]));
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn the_pid_namespace_can_be_read() {
        let space = platform::space().unwrap();
        assert_eq!(platform::space().as_ref(), Some(&space));
        let (machine, number) = space.rsplit_once('-').unwrap();
        assert!(platform::boot().unwrap().starts_with(machine));
        assert!(number.parse::<u64>().unwrap() > 0 && !space.contains('.'));
        assert!(!platform::from_inside());
    }

    fn state(tasks: Vec<(TaskStatus, &str, &str)>) -> State {
        let mut state = State::default();
        for (id, (status, group, worker)) in tasks.into_iter().enumerate() {
            let envs = [("PUEUE_GROUP", group), ("PUEUE_WORKER_ID", worker)];
            let envs = envs.map(|(k, v)| (k.to_string(), v.to_string()));
            let mut task = Task::new(
                "true".into(),
                "/".into(),
                HashMap::from(envs),
                group.into(),
                status,
                vec![],
                0,
                None,
            );
            task.id = id;
            state.tasks.insert(id, task);
        }
        state
    }

    #[test]
    fn the_jobs_to_end_are_those_that_were_running() {
        let now = Local::now();
        let running = || TaskStatus::Running {
            enqueued_at: now,
            start: now,
        };
        let paused = TaskStatus::Paused {
            enqueued_at: now,
            start: now,
        };
        let queued = TaskStatus::Queued { enqueued_at: now };
        let all = || {
            vec![
                record(1, "a", "0", 10), // an earlier job in the same place as 2
                record(2, "a", "0", 20),
                record(3, "a", "1", 21), // ended
                record(4, "b", "0", 22),
                record(5, "c", "0", 31), // started just before the daemon died
            ]
        };
        let pgids = |records: Vec<&Record>| records.iter().map(|r| r.pgid).collect::<Vec<_>>();
        let ends = |state, saved| {
            let all = all();
            let (running, unsaved) = unfinished(&all, &state, at(saved));
            let running = running.into_iter().map(|(_, r)| r).collect();
            (pgids(running), pgids(unsaved))
        };
        let tasks = vec![
            (running(), "a", "0"),
            (paused, "b", "0"),
            (queued, "a", "1"),
        ];
        assert_eq!(ends(state(tasks), 30), (vec![2, 4], vec![5]));
        assert_eq!(ends(state(vec![]), 40), (vec![], vec![]));
        // A job that has left no record.
        let tasks = vec![(running(), "z", "0")];
        assert_eq!(ends(state(tasks), 40), (vec![], vec![]));
    }

    #[test]
    fn a_job_that_was_started_and_not_saved_is_marked_as_killed() {
        let now = Local::now();
        let queued = || TaskStatus::Queued { enqueued_at: now };
        let mut s = state(vec![
            (queued(), "b", "0"),
            (queued(), "a", "0"),
            (queued(), "a", "0"),
            (queued(), "a", "0"),
        ]);
        let killed = |s: &State| -> Vec<usize> {
            let is = |t: &&Task| {
                matches!(
                    t.status,
                    TaskStatus::Done {
                        result: TaskResult::Killed,
                        ..
                    }
                )
            };
            s.tasks.values().filter(is).map(|t| t.id).collect()
        };
        mark_killed(&mut s, &record(9, "a", "0", 10));
        assert_eq!(killed(&s), [1]);
        s.tasks.get_mut(&3).unwrap().priority = 1;
        mark_killed(&mut s, &record(9, "a", "0", 10));
        assert_eq!(killed(&s), [1, 3]);
        mark_killed(&mut s, &record(9, "c", "0", 10));
        assert_eq!(killed(&s), [1, 3]);
    }

    /// The words for the results that the queue has after `settle`, `-` for a task without one.
    fn settled(left: &Left, killed: bool, tasks: Vec<(TaskStatus, &str, &str)>) -> Vec<String> {
        let dir = Dir::new("qrun-unit-settle");
        let path = dir.0.join("state.json");
        fs::write(&path, serde_json::to_vec(&state(tasks)).unwrap()).unwrap();
        let file = fs::File::options().write(true).open(&path).unwrap();
        file.set_modified(at(30)).unwrap();
        left.settle(killed, &path, Instant::now()).unwrap();
        let (state, _) = saved_state(&path).unwrap();
        let word = |t: &Task| match &t.status {
            TaskStatus::Done { result, .. } => format!("{result:?}"),
            _ => "-".into(),
        };
        state.tasks.values().map(word).collect()
    }

    #[test]
    fn a_job_that_the_queue_calls_running_gets_the_result_that_is_known() {
        let now = Local::now();
        let running = || TaskStatus::Running {
            enqueued_at: now,
            start: now,
        };
        let queued = || TaskStatus::Queued { enqueued_at: now };
        let done = TaskStatus::Done {
            enqueued_at: now,
            start: now,
            end: now,
            result: TaskResult::Success,
        };
        let noted = |result, time| Ended {
            result,
            time: at(time),
        };
        let left = Left {
            // The last one started when the queue could no longer be saved.
            records: vec![record(8, "a", "0", 20), record(9, "b", "0", 31)],
            results: BTreeMap::from([
                (0, noted(TaskResult::Failed(3), 31)),
                // Of an earlier task with the same id.
                (1, noted(TaskResult::Success, 29)),
                (2, noted(TaskResult::Failed(4), 31)),
                (3, noted(TaskResult::Success, 31)),
                // It left no record, so it did not run.
                (4, noted(TaskResult::Failed(125), 31)),
            ]),
            family: None,
            away: None,
        };
        let tasks = || {
            vec![
                (running(), "a", "0"),
                (running(), "a", "1"),
                (done.clone(), "a", "0"),
                (queued(), "b", "0"),
                (queued(), "c", "0"),
            ]
        };
        let by_itself = settled(&left, false, tasks());
        assert_eq!(
            by_itself,
            ["Failed(3)", "Errored", "Success", "Success", "-"]
        );
        let crashed = settled(&left, true, tasks());
        assert_eq!(crashed, ["Failed(3)", "Killed", "Success", "Success", "-"]);
        // Its directory was deleted.
        let nothing = settled(&Left::default(), false, tasks());
        assert_eq!(nothing, ["Errored", "Errored", "Success", "-", "-"]);
    }

    #[test]
    fn a_job_that_could_not_be_recorded_is_known_by_its_output() {
        let two = format!("{NOT_RECORDED}/d/jobs/7\n{IF_DELETED}wait\n");
        let known = |error: &str| Some(("/d/jobs/7", error.to_string()));
        assert_eq!(not_recorded(&two), known(""));
        for error in ["sh: no", "sh: no\nsh: room"] {
            assert_eq!(not_recorded(&format!("{error}\n{two}")), known(error));
        }
        // A job that prints what another one has said.
        for other in [
            format!("{two}more\n"),
            format!("more\n{two}"),
            two.replace('\n', "\n> "),
            two.trim_end().into(),
        ] {
            assert_eq!(not_recorded(&other), None, "{other}");
        }
        assert_eq!(not_recorded(""), None);
    }

    #[test]
    fn only_a_queue_file_that_cannot_be_read_is_renamed() {
        let dir = Dir::new("qrun-unit-keep");
        let path = dir.0.join("state.json");
        assert_eq!(keep_unreadable(&path).unwrap(), None);
        fs::write(&path, serde_json::to_vec(&state(vec![])).unwrap()).unwrap();
        assert_eq!(keep_unreadable(&path).unwrap(), None);
        assert!(path.exists());

        let mut all = vec![];
        for bad in [&b""[..], b"{\"tasks\": [", b"\xff", b"[]"] {
            fs::write(&path, bad).unwrap();
            let kept = keep_unreadable(&path).unwrap().unwrap();
            assert!(!path.exists());
            all.push((kept, bad));
        }
        for (kept, bad) in all {
            assert_eq!(fs::read(kept).unwrap(), bad);
        }
        // Something that is no file at all.
        fs::create_dir(&path).unwrap();
        assert!(keep_unreadable(&path).unwrap().unwrap().is_dir());
    }

    /// Start a job the way pueue does.
    fn start(dir: &Path, command: &str) -> Output {
        start_in(dir, None, command)
    }

    fn start_in(dir: &Path, still: Option<&Path>, command: &str) -> Output {
        let parts = shell_command(dir, still);
        assert!(parts[..4].iter().all(|p| !p.contains("{{")), "{parts:?}");
        let mut c = Command::new(&parts[0]);
        c.args(&parts[1..4]).arg(command);
        c.env("PUEUE_GROUP", "a/b c").env("PUEUE_WORKER_ID", "3");
        c.output().unwrap()
    }

    #[test]
    fn a_job_records_itself_and_then_runs() {
        let dir = Dir::new("qrun-unit-it's {{a}} $HOME");
        let o = start(&dir.0, "echo $$ $0 $#; exit 3");
        assert_eq!(o.status.code(), Some(3));
        let text = String::from_utf8(o.stdout).unwrap();
        let pid = text.strip_suffix(" /bin/sh 0\n").unwrap();
        let all = records(&dir.0).unwrap();
        assert_eq!(all.len(), 1);
        assert_eq!(all[0].pgid.to_string(), pid);
        assert_eq!((&*all[0].group, &*all[0].worker), ("a/b c", "3"));

        tidy(&dir.0, all[0].time);
        assert_eq!(records(&dir.0).unwrap().len(), 1);
        tidy(&dir.0, all[0].time + Duration::from_secs(1));
        assert_eq!(records(&dir.0).unwrap(), []);
    }

    #[test]
    fn a_job_records_itself_also_where_the_directory_was_moved_to() {
        let dir = Dir::new("qrun-unit-moved's {{a}}");
        let (before, after) = (dir.0.join("a"), dir.0.join("b {{c}} it's"));
        fs::create_dir(&after).unwrap();
        let o = start_in(&before, Some(&after), "exit 3");
        assert_eq!(o.status.code(), Some(3), "{o:?}");
        let moved = records(&after).unwrap().len();
        // Another one has taken its place.
        fs::create_dir(&before).unwrap();
        start_in(&before, Some(&after), "exit 4");
        let replaced = [&before, &after].map(|d| records(d).unwrap().len());
        // The other way leads nowhere, or to the same one.
        for still in [&dir.0.join("no"), &dir.0.join("a/../a")] {
            let o = start_in(&before, Some(still), "exit 4");
            assert_eq!(o.status.code(), Some(4), "{o:?}");
        }
        let counts = [&before, &after].map(|d| records(d).unwrap().len());
        // Nothing leads to it: the line has the path that everybody knows.
        let o = start_in(&dir.0.join("c"), Some(&dir.0.join("no")), "echo ran");
        assert_eq!((o.status.code(), &*o.stdout), (Some(125), &b""[..]));
        let text = String::from_utf8(o.stderr).unwrap();

        assert_eq!((moved, replaced, counts), (1, [0, 2], [2, 2]));
        assert!(text.contains("/c/"), "{text}");
    }

    #[test]
    fn a_job_that_cannot_record_itself_does_not_run() {
        let dir = Dir::new("qrun-unit-norec");
        let o = start(&dir.0.join("jobs/boot"), "echo ran");
        assert_eq!(o.status.code(), Some(125));
        assert_eq!(o.stdout, b"");
        let text = String::from_utf8(o.stderr).unwrap();
        assert!(text.contains("qrun: this job did not run, "), "{text}");
        let file = dir.0.join("pueue.pid");
        let advice = format!(
            "stop the daemon with kill (its process id is in {}; if it was started in another container, the number \
             counts only there); ",
            file.display()
        );
        assert!(text.contains(&advice), "{text}");
        assert!(text.lines().last().unwrap().starts_with(IF_DELETED));
    }

    #[test]
    fn a_live_process_is_found_with_its_start() {
        use std::os::unix::process::CommandExt;
        let mut child = Command::new("sleep")
            .arg("60")
            .process_group(0)
            .spawn()
            .unwrap();
        let pid = child.id() as i32;
        let found = group(pid).unwrap();
        child.kill().unwrap();
        // Not waited for: it is a zombie now, and that is as good as gone.
        let deadline = Instant::now() + Duration::from_secs(10);
        while !group(pid).unwrap().is_empty() && Instant::now() < deadline {
            std::thread::sleep(POLL);
        }
        let zombie = group(pid).unwrap();
        child.wait().unwrap();
        let gone = group(pid).unwrap();

        assert_eq!(found.len(), 1);
        assert_eq!(found[0].pid, pid);
        assert_eq!(found[0].family, platform::family(std::process::id() as i32));
        assert!(found[0].start.is_some() && found[0].family.is_some());
        assert_eq!(zombie, []);
        assert_eq!(gone, []);
        assert_eq!(platform::boot(), platform::boot());
        assert!(platform::boot().is_some());
    }
}
