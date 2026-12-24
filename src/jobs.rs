//! The jobs that a daemon leaves running when it dies without stopping them. Every job records its
//! process group before it starts, and the next daemon ends the groups of the jobs that were running
//! ([decision](../docs/decisions/2026-12-24-end-jobs-of-a-dead-daemon.md)).
//!
//! `jobs/` in the daemon's directory holds one directory for each daemon: `BOOT.FAMILY.PID`, with
//! `.ended` after it once the next daemon has taken it over. In it is a file for each job, named after
//! its process group.
use chrono::Local;
use pueue_lib::{State, Task, TaskResult, TaskStatus};
use std::cmp::Reverse;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

/// How long a new daemon waits for the processes it has ended to be gone.
const END_LIMIT: Duration = Duration::from_secs(3);
const POLL: Duration = Duration::from_millis(20);
const TIDY_EVERY: Duration = Duration::from_secs(3600);
/// A record younger than this is never tidied away: its process group may just have started.
const TIDY_AGE: Duration = Duration::from_secs(60);
const ENDED: &str = ".ended";

/// A live process.
#[derive(Clone, Debug, PartialEq)]
struct Process {
    pid: i32,
    /// What all processes that come from one daemon share, and others do not.
    family: u64,
    /// In a unit of the platform's own, the same as in `Record`.
    start: u64,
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
    fn read(path: &Path) -> Option<Record> {
        let pgid = path.file_name()?.to_str()?.parse().ok()?;
        let text = fs::read_to_string(path).ok()?;
        let meta = fs::metadata(path).ok()?;
        let (stat, place) = text.split_once('\n')?;
        let (worker, group) = place.split_once(' ')?;
        Some(Record {
            pgid,
            group: group.into(),
            worker: worker.into(),
            time: meta.modified().ok()?,
            start: platform::recorded_start(stat, &meta),
        })
    }
}

fn records(dir: &Path) -> io::Result<Vec<Record>> {
    let mut all = vec![];
    for entry in fs::read_dir(dir)? {
        all.extend(Record::read(&entry?.path()));
    }
    Ok(all)
}

/// The shell command by which pueue starts a job: it writes the record into `dir` and then becomes
/// the `sh -c COMMAND` that pueue would have started, in the same process. It sets no variable, as
/// that could change one of the job's. If the record is not there afterwards the job must not run:
/// nobody could end it, or a new daemon has already looked for such jobs.
pub fn shell_command(dir: &Path) -> Vec<String> {
    let dir = dir.to_string_lossy().replace('\'', r"'\''");
    // pueue replaces what is in double braces.
    let dir = dir.replace('{', "{''");
    let script = format!(
        r#"set -- "$1" '{dir}'/$$
({stat} printf '%s\n%s %s' "$stat" "$PUEUE_WORKER_ID" "$PUEUE_GROUP") >|"$2" && [ -e "$2" ] || {{
echo "qrun: cannot record this job in $2" >&2
exit 125
}}
exec sh -c "$1""#,
        stat = platform::READ_STAT,
    );
    let command = "{{ pueue_command_string }}".into();
    vec!["sh".into(), "-c".into(), script, "sh".into(), command]
}

/// The records of the jobs that were running for the daemon that died, and of those it had started
/// without saving that. `state` is the queue as it saved it last, at the time `saved`.
fn unfinished(records: &[Record], state: &State, saved: SystemTime) -> (Vec<Record>, Vec<Record>) {
    let is_running = |t: &&Task| {
        matches!(
            t.status,
            TaskStatus::Running { .. } | TaskStatus::Paused { .. }
        )
    };
    let record_of = |t: &Task| {
        let (group, worker) = (t.envs.get("PUEUE_GROUP")?, t.envs.get("PUEUE_WORKER_ID")?);
        let same_place = |r: &&Record| r.group == *group && r.worker == *worker;
        records.iter().filter(same_place).max_by_key(|r| r.time)
    };
    let running: Vec<Record> = state
        .tasks
        .values()
        .filter(is_running)
        .filter_map(record_of)
        .cloned()
        .collect();
    // pueue saves the queue right after it has started a job, and when a job has ended.
    let unsaved = |r: &&Record| r.time >= saved && !running.contains(r);
    let unsaved = records.iter().filter(unsaved).cloned().collect();
    (running, unsaved)
}

/// Note in the queue that the job of this record, which the queue still calls queued, was killed.
/// Otherwise it would run a second time. It is the one that pueue takes first from its group.
fn mark_killed(state: &mut State, record: &Record) {
    let queued = state.tasks.values_mut().filter_map(|t| match t.status {
        TaskStatus::Queued { enqueued_at } if t.group == record.group => Some((t, enqueued_at)),
        _ => None,
    });
    let first = queued.max_by_key(|(t, _)| (t.priority, Reverse(t.id)));
    if let Some((task, enqueued_at)) = first {
        task.status = TaskStatus::Done {
            enqueued_at,
            start: record.time.into(),
            end: Local::now(),
            result: TaskResult::Killed,
        };
    }
}

/// End the jobs that have their records in `dir`, and see to it that none of them runs again.
fn end_all(dir: &Path, family: u64, state_file: &Path, deadline: Instant) -> Result<(), String> {
    let failed = |e: io::Error| format!("cannot use {}: {e}", dir.display());
    let records = records(dir).map_err(failed)?;
    let Some((mut state, saved)) = saved_state(state_file) else {
        // Nobody knows which of them were running.
        return records.iter().try_for_each(|r| end(r, family, deadline));
    };
    let (running, unsaved) = unfinished(&records, &state, saved);
    for record in running.iter().chain(&unsaved) {
        end(record, family, deadline)?;
    }
    // Last, because the file is then newer than the records.
    if !unsaved.is_empty() {
        for record in &unsaved {
            mark_killed(&mut state, record);
        }
        let new = state_file.with_extension("json.qrun");
        let text = serde_json::to_vec(&state).map_err(|e| failed(e.into()))?;
        fs::write(&new, text).map_err(failed)?;
        fs::rename(&new, state_file).map_err(failed)?;
    }
    Ok(())
}

/// Whether the live processes of a process group are those of the recorded job, and not of somebody
/// who was given its number later. No number is given out while a process group has it.
fn is_job(record: &Record, family: u64, group: &[Process]) -> bool {
    let fits =
        |p: &Process| p.family == family && (p.pid != record.pgid || p.start <= record.start);
    !group.is_empty() && group.iter().all(fits)
}

/// End a job the way `cancel` does, and wait until its processes are gone.
fn end(record: &Record, family: u64, deadline: Instant) -> Result<(), String> {
    while is_job(record, family, &platform::group(record.pgid)) {
        if Instant::now() > deadline {
            return Err(format!(
                "cannot end process group {}, a job of a daemon that died",
                record.pgid
            ));
        }
        // SAFETY: no pointers. A failure shows in the next round.
        unsafe { libc::kill(-record.pgid, libc::SIGKILL) };
        std::thread::sleep(POLL);
    }
    Ok(())
}

/// End what the daemons before this one left running, and make the directory for the records of this
/// one's jobs. The caller holds the lifetime lock and has not started pueue, which overwrites the
/// queue file. What fails here is done again by the next daemon.
pub fn take_over(daemon_dir: &Path) -> Result<PathBuf, String> {
    let jobs = daemon_dir.join("jobs");
    let failed = |e: io::Error| format!("cannot use {}: {e}", jobs.display());
    fs::create_dir_all(&jobs).map_err(failed)?;
    let mut old = vec![];
    for entry in fs::read_dir(&jobs).map_err(failed)? {
        let path = entry.map_err(failed)?.path();
        if !path.is_dir() {
            continue;
        }
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        // From here on a job that is just starting finds no place for its record, and ends.
        let ended = jobs.join(format!("{}{ENDED}", name.trim_end_matches(ENDED)));
        fs::rename(&path, &ended).map_err(failed)?;
        old.push(ended);
    }
    let boot = platform::boot();
    let deadline = Instant::now() + END_LIMIT;
    for dir in old {
        let name = dir.file_name().unwrap_or_default().to_string_lossy();
        let mut parts = name.split('.');
        let same_boot = parts.next() == Some(&boot);
        if let (true, Some(Ok(family))) = (same_boot, parts.next().map(str::parse)) {
            end_all(&dir, family, &daemon_dir.join("state.json"), deadline)?;
        }
        fs::remove_dir_all(&dir).map_err(failed)?;
    }
    let pid = std::process::id();
    let dir = jobs.join(format!("{boot}.{}.{pid}", platform::family(pid as i32)));
    fs::create_dir(&dir).map_err(failed)?;
    Ok(dir)
}

fn saved_state(path: &Path) -> Option<(State, SystemTime)> {
    let saved = fs::metadata(path).ok()?.modified().ok()?;
    let state = serde_json::from_slice(&fs::read(path).ok()?).ok()?;
    Some((state, saved))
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
        if r.time < before && platform::group(r.pgid).is_empty() {
            let _ = fs::remove_file(dir.join(r.pgid.to_string()));
        }
    }
}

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
    pub fn boot() -> String {
        let mut text = [0u8; 64];
        let mut size = text.len();
        let name = c"kern.bootsessionuuid".as_ptr();
        // SAFETY: the pointers are to locals, and `size` is the size of the buffer.
        let r = unsafe {
            let to = text.as_mut_ptr().cast();
            libc::sysctlbyname(name, to, &mut size, std::ptr::null_mut(), 0)
        };
        if r != 0 {
            return "unknown".into();
        }
        let text = String::from_utf8_lossy(&text[..size]);
        text.trim_end_matches('\0').replace('.', "-")
    }

    /// The process's coalition: launchd gives every job it starts one of its own, its processes stay
    /// in it for life, and the number is not used again before a restart. All launchd jobs share one
    /// session, so that would not tell them apart; it is the next best if the call fails.
    pub fn family(pid: i32) -> u64 {
        // <sys/proc_info.h> in the kernel's sources; not in the SDK.
        const PROC_PIDCOALITIONINFO: i32 = 20;
        let mut info = [0u64; 5];
        let size = std::mem::size_of_val(&info) as i32;
        // SAFETY: the buffer is a local of the given size.
        unsafe {
            let to = info.as_mut_ptr().cast::<c_void>();
            if libc::proc_pidinfo(pid, PROC_PIDCOALITIONINFO, 0, to, size) > 0 {
                info[0]
            } else {
                libc::getsid(pid) as u64
            }
        }
    }

    fn process(pid: i32) -> Option<Process> {
        // Before the other call, which then shows that the process still lived.
        let family = family(pid);
        // SAFETY: the struct is plain numbers, and the buffer is a local of the given size.
        let info = unsafe {
            let mut info: libc::proc_bsdinfo = std::mem::zeroed();
            let size = std::mem::size_of_val(&info) as i32;
            let to = (&raw mut info).cast::<c_void>();
            if libc::proc_pidinfo(pid, libc::PROC_PIDTBSDINFO, 0, to, size) != size {
                return None;
            }
            info
        };
        (info.pbi_status != libc::SZOMB).then_some(Process {
            pid,
            family,
            start: info.pbi_start_tvsec,
        })
    }

    /// The live processes of a process group.
    pub fn group(pgid: i32) -> Vec<Process> {
        // <sys/proc_info.h>
        const PROC_PGRP_ONLY: u32 = 2;
        let mut pids = vec![0i32; 1024];
        loop {
            let size = std::mem::size_of_val(&pids[..]) as i32;
            let to = pids.as_mut_ptr().cast::<c_void>();
            // SAFETY: the buffer has the given size.
            let got = unsafe { libc::proc_listpids(PROC_PGRP_ONLY, pgid as u32, to, size) };
            if got < size {
                pids.truncate(got.max(0) as usize / std::mem::size_of::<i32>());
                break;
            }
            pids = vec![0; pids.len() * 2];
        }
        pids.retain(|p| *p > 0);
        pids.into_iter().filter_map(process).collect()
    }
}

#[cfg(not(target_os = "macos"))]
mod platform {
    use super::*;

    /// The shell's own line in `/proc`, which holds its start time.
    pub const READ_STAT: &str = "read -r stat <\"/proc/$$/stat\";";

    /// The part of a line in `/proc/PID/stat` after the program's name, which can hold anything.
    fn fields(stat: &str) -> Vec<&str> {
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

    /// Another one after each start of the machine or the container.
    pub fn boot() -> String {
        let read = |path| fs::read_to_string(path).unwrap_or_default();
        let id = read("/proc/sys/kernel/random/boot_id");
        let init = start(&fields(&read("/proc/1/stat"))).unwrap_or(0);
        format!("{}-{init}", id.trim())
    }

    /// The process's session. The daemon leads one of its own.
    pub fn family(pid: i32) -> u64 {
        // SAFETY: no pointers.
        unsafe { libc::getsid(pid) as u64 }
    }

    /// The live processes of a process group.
    pub fn group(pgid: i32) -> Vec<Process> {
        let process = |entry: fs::DirEntry| {
            let pid = entry.file_name().to_str()?.parse().ok()?;
            let stat = fs::read_to_string(entry.path().join("stat")).ok()?;
            let fields = fields(&stat);
            let zombie = matches!(*fields.first()?, "Z" | "X");
            let own = fields.get(2)?.parse() == Ok(pgid);
            (own && !zombie).then_some(Process {
                pid,
                family: fields.get(3)?.parse().ok()?,
                start: start(&fields)?,
            })
        };
        let Ok(entries) = fs::read_dir("/proc") else {
            return vec![];
        };
        entries.flatten().filter_map(process).collect()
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
        Process { pid, family, start }
    }

    #[test]
    fn only_the_processes_of_the_job_count_as_the_job() {
        let r = record(100, "g", "0", 50);
        let is = |group: &[Process]| is_job(&r, 7, group);
        assert!(is(&[process(100, 7, 50), process(101, 7, 60)]));
        // Its first process is gone.
        assert!(is(&[process(101, 7, 60)]));
        assert!(!is(&[]));
        // Another program's.
        assert!(!is(&[process(100, 8, 50)]));
        assert!(!is(&[process(101, 8, 60)]));
        // The number was given out again, to a process of another job.
        assert!(!is(&[process(100, 7, 51), process(101, 7, 60)]));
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
        let pgids = |records: Vec<Record>| records.iter().map(|r| r.pgid).collect::<Vec<_>>();
        let ends = |state, saved| {
            let (running, unsaved) = unfinished(&all(), &state, at(saved));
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

    /// Start a job the way pueue does.
    fn start(dir: &Path, command: &str) -> Output {
        let parts = shell_command(dir);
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
        let pid = text.strip_suffix(" sh 0\n").unwrap();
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
    fn a_job_that_cannot_record_itself_does_not_run() {
        let dir = Dir::new("qrun-unit-norec");
        let o = start(&dir.0.join("gone"), "echo ran");
        assert_eq!(o.status.code(), Some(125));
        assert_eq!(o.stdout, b"");
        let text = String::from_utf8(o.stderr).unwrap();
        assert!(text.contains("qrun: cannot record this job in "), "{text}");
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
        let found = platform::group(pid);
        child.kill().unwrap();
        // Not waited for: it is a zombie now, and that is as good as gone.
        let deadline = Instant::now() + Duration::from_secs(10);
        while !platform::group(pid).is_empty() && Instant::now() < deadline {
            std::thread::sleep(POLL);
        }
        let zombie = platform::group(pid);
        child.wait().unwrap();

        assert_eq!(found.len(), 1);
        assert_eq!(found[0].pid, pid);
        assert_eq!(found[0].family, platform::family(std::process::id() as i32));
        assert_eq!(zombie, []);
        assert_eq!(platform::boot(), platform::boot());
        assert_ne!(platform::boot(), "unknown");
    }
}
