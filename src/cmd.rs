//! The qrun commands.
// A write that fails must not end a command: see `out`.
#![deny(clippy::print_stdout, clippy::print_stderr)]
use crate::config::{self, Config};
use crate::daemon::{self, Lock};
use crate::deadlock::{self, Target, Wait};
use crate::fmt::{self, COMMAND_WIDTH};
use crate::holders::Holders;
use crate::input::{self, Input};
use crate::jobs::{self, Running};
use crate::out;
use crate::place::Files;
use crate::project::{self, Project, Projects};
use crate::pueue::{self, Client, Error, Outcome, Result, Snapshot, State, Task};
use crate::quote;
use crate::status_last::{self, Shown};
use crate::stopped;
use crate::tail::{self, Tail, PIECE};
use crate::tree::Uninterrupted;
use crate::waited::{self, Waiting};
use crate::watch::Size;
use chrono::{DateTime, Local, NaiveDateTime, Utc};
use serde_json::{json, Value};
use std::cell::{Cell, RefCell};
use std::collections::BTreeSet;
#[cfg(target_os = "macos")]
use std::ffi::CString;
use std::fs::{self, File, Permissions};
use std::io::{self, ErrorKind, IsTerminal, Read, Seek, Write};
use std::os::fd::AsRawFd;
#[cfg(target_os = "macos")]
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

/// How long saved files stay, and in the daemon a finished task that nobody has collected.
const KEEP: Duration = Duration::from_secs(7 * 86400);
/// How long a task is kept from starting, so that it can be removed meanwhile. Nothing relies on this being
/// long enough: see `take_back`.
const STASHED: Duration = Duration::from_secs(10);
/// The pause between two questions to the daemon while a task is waited for. The daemon itself looks
/// for finished jobs every 300 ms.
const POLL: Duration = Duration::from_millis(250);
/// How long `cancel` waits for a job that has just started to record itself, before it has the daemon stop the
/// job. The daemon notices within 300 ms that a job has ended.
const RECORD_LIMIT: Duration = Duration::from_millis(500);
/// How many characters of a bad directory are shown: the longest path of macOS, so one that can exist is whole.
const DIR_WIDTH: usize = 1024;
/// What stands before the command of a task in the table, if each wait for it was stopped.
const NOBODY_WAITS: &str = "(nobody waits) ";
/// The columns of the table of `status`. The longest state has seven characters.
const STATE_WIDTH: usize = 7;
const PROJECT_MOST: usize = 24;
const DIR_MOST: usize = 40;
/// What a narrow window leaves of the project, and of the directory.
const SHARE_LEAST: usize = 10;
/// For how much of a command, after the mark, the project and the directory give way.
const COMMAND_LEAST: usize = 20;
/// The result of a task that was cancelled before it ran: its word and its exit code.
const CANCELLED: (&str, i32) = ("cancelled", 130);
/// Under Gemini CLI, how long `run` and `wait` are silent before they say that they still wait. It ends a
/// command that prints nothing for 5 minutes.
const SILENCE: Duration = Duration::from_secs(4 * 60);
const _: () = assert!(POLL.as_millis() >= 250, "waiting must stay cheap");

/// A finished task, read from pueue or from the metadata file left behind.
#[derive(Debug)]
pub struct Finished {
    pub id: u64,
    pub created_at: DateTime<Utc>,
    pub command: String,
    pub word: String,
    pub exit: i32,
    pub waited: f64,
    pub ran: f64,
    /// Why the job could not be started, if that is so.
    pub reason: Option<String>,
    /// `None` for a task that never ran.
    pub log: Option<PathBuf>,
    /// If the log or the result could not be saved, the line that says so. The task is still in the daemon then,
    /// and `log` can be the daemon's own file.
    pub unsaved: Option<String>,
}

fn secs_between(a: Option<DateTime<Utc>>, b: Option<DateTime<Utc>>) -> f64 {
    match (a, b) {
        (Some(a), Some(b)) => (b - a).num_milliseconds().max(0) as f64 / 1000.0,
        _ => 0.0,
    }
}

/// `YYYYMMDD-HHMMSS.UUUUUUZ-ID.log`, from the task's creation time. In UTC, so that every process
/// finds the same name, and later names sort later.
fn log_name(created_at: DateTime<Utc>, id: u64) -> String {
    format!("{}Z-{id}.log", created_at.format("%Y%m%d-%H%M%S%.6f"))
}

/// The id in the name of a saved file. `None` for each name that `log_name` does not give, or `save_output` and
/// `save_result` with it: whoever sets `QRUN_HOME` can have a `logs/` with files of their own.
fn saved_id(name: &str) -> Option<u64> {
    let (stem, "log" | "json" | "part") = name.rsplit_once('.')? else {
        return None;
    };
    let (time, id) = stem.split_once("Z-")?;
    let time = NaiveDateTime::parse_from_str(time, "%Y%m%d-%H%M%S%.f").ok()?;
    let id = id.parse().ok()?;
    // Reading takes more than is written, such as a time with fewer digits.
    (log_name(time.and_utc(), id).strip_suffix(".log") == Some(stem)).then_some(id)
}

/// Where the log of a task is saved. Its result has the same name with the extension `json`.
fn log_file(created_at: DateTime<Utc>, id: u64) -> PathBuf {
    config::log_dir().join(log_name(created_at, id))
}

/// `log_file`, in a directory that exists.
fn new_log_file(t: &Task) -> Result<PathBuf> {
    let dir = config::log_dir();
    // `QRUN_HOME` was moved away under a command that waits. It could not be moved back over a new one.
    let made = match config::qrun_home() {
        Some(_) if !config::daemon_dir().exists() => Err(io::ErrorKind::NotFound.into()),
        _ => daemon::create_private_dir(&dir),
    };
    made.map_err(|e| Error::fail(format!("qrun: cannot create {}: {e}", dir.display())))?;
    Ok(log_file(t.created_at, t.id))
}

/// Give the saved log its own time and mode, as if it had been written now. The time says when it is pruned, and a job
/// can have printed its last line a week before its end.
fn as_new(file: &File, mode: Permissions) -> io::Result<()> {
    file.set_permissions(mode)?;
    file.set_modified(SystemTime::now())
}

/// Make the daemon's file, open as `from`, the log at `path`, without room for a second copy. False if that cannot
/// be done; then `part` may be gone, and nothing else has changed. Here `path` gets a clone, which shares the blocks and
/// not the later changes.
#[cfg(target_os = "macos")]
fn without_copy(from: &File, _: &Path, part: &Path, path: &Path, mode: Permissions) -> bool {
    let Ok(to) = CString::new(part.as_os_str().as_bytes()) else {
        return false;
    };
    // Only a new file can be a clone.
    let _ = fs::remove_file(part);
    // SAFETY: an open file and a string that ends with NUL, both of which live longer than the call.
    let cloned = unsafe { libc::fclonefileat(from.as_raw_fd(), libc::AT_FDCWD, to.as_ptr(), 0) };
    cloned == 0
        && File::open(part).is_ok_and(|new| as_new(&new, mode).is_ok())
        && fs::rename(part, path).is_ok()
}

/// As above. Here the file itself is moved, because ext4 has no clones, and only if nobody can write to it any more: a
/// process that the job has detached would go on changing the saved log. It is moved in one step, so a qrun that is
/// killed leaves it in one of the two places, and `save_output` finds it in both.
#[cfg(not(target_os = "macos"))]
fn without_copy(from: &File, source: &Path, part: &Path, path: &Path, mode: Permissions) -> bool {
    // SAFETY: this is only about an open file, and takes no pointer.
    let lease =
        |kind: libc::c_int| unsafe { libc::fcntl(from.as_raw_fd(), libc::F_SETLEASE, kind) } == 0;
    // Linux gives a read lease only for a file that nobody has open for writing. That answer is all it is taken for.
    let moved = lease(libc::F_RDLCK)
        && lease(libc::F_UNLCK)
        && as_new(from, mode).is_ok()
        && fs::rename(source, path).is_ok();
    if moved {
        let _ = fs::remove_file(part);
    }
    moved
}

/// Save what a task has printed so far, byte for byte, as its log. Returns the path. The output of a task that has
/// ended may be moved there. The caller holds the lock: a task that is collected meanwhile would leave half a log. A
/// log that another process is reading is replaced, not changed.
fn save_output(client: &Client, t: &Task) -> Result<PathBuf> {
    let path = new_log_file(t)?;
    let output = client.output(t)?;
    if output.is_none() && path.exists() {
        // The task was collected before, and the daemon could not save that it removed it. Or its output was moved,
        // and its result was not saved.
        return Ok(path);
    }
    let part = path.with_extension("part");
    let save = || {
        let mut to = File::create(&part)?;
        if let Some(from) = output {
            let mode = to.metadata()?.permissions();
            let source = pueue::output_path(t);
            if t.state.is_done() && without_copy(&from, &source, &part, &path, mode) {
                return Ok(());
            }
            to = File::create(&part)?;
            // Not to the end of the file: a job that prints fast could keep that out of reach.
            let len = from.metadata()?.len();
            io::copy(&mut from.take(len), &mut to)?;
        }
        fs::rename(&part, &path)
    };
    save().map_err(|e| {
        let _ = fs::remove_file(&part);
        Error::fail(format!("qrun: cannot write {}: {e}", path.display()))
    })?;
    Ok(path)
}

/// Delete the saved files that are older than a week, also what a killed qrun has left of one.
pub fn prune_logs() {
    let Ok(entries) = fs::read_dir(config::log_dir()) else {
        return;
    };
    let cutoff = SystemTime::now() - KEEP;
    for e in entries.flatten() {
        if e.file_name().to_str().and_then(saved_id).is_none() {
            continue;
        }
        // Of a link, this is about the link itself.
        let Ok(m) = e.metadata() else {
            continue;
        };
        if daemon::is_own_file(&m) && m.modified().is_ok_and(|time| time < cutoff) {
            let _ = fs::remove_file(e.path());
        }
    }
}

/// Whether a task ended more than a week ago. One that is queued or running has no end.
fn is_old(t: &Task, now: DateTime<Utc>) -> bool {
    t.state.is_done() && t.end.is_some_and(|end| now - KEEP > end)
}

/// Remove from the daemon the finished tasks that nobody has collected for a week, with their output
/// and environment, and what is written down about waits for tasks that are gone, and about their projects. The
/// caller holds the lock. What fails is left for the next time: it must not hide the result that the caller has just saved.
fn prune_tasks(client: &Client) {
    let now = Utc::now();
    let Ok(tasks) = client.status() else {
        return;
    };
    let (old, others): (Vec<Task>, Vec<Task>) = tasks.into_iter().partition(|t| is_old(t, now));
    let ids: Vec<u64> = others.iter().map(|t| t.id).collect();
    waited::forget_all_but(&ids);
    project::forget_all_but(&ids);
    if !old.is_empty() {
        let _ = client.remove_all(&old);
    }
}

/// Save the result of a task to `path`. A file that could not be written whole is not left behind.
fn save_result(path: &Path, t: &Task, fin: &Finished) -> Result<()> {
    let meta = json!({
        "id": fin.id, "group": t.group, "command": t.command, "dir": t.path,
        "created_at": t.created_at.to_rfc3339(), "result": fin.word, "exit": fin.exit,
        "reason": fin.reason, "waited_s": fin.waited, "ran_s": fin.ran, "log": fin.log,
    });
    fs::write(path, meta.to_string()).map_err(|e| {
        let _ = fs::remove_file(path);
        Error::fail(format!("qrun: cannot write {}: {e}", path.display()))
    })
}

/// Where the result of a task that never ran is saved. `qrun log` on a queued task leaves an empty log,
/// which is deleted here. The caller holds the lock.
fn result_without_log(t: &Task) -> Result<PathBuf> {
    let log = new_log_file(t)?;
    match fs::remove_file(&log) {
        Err(e) if e.kind() != ErrorKind::NotFound => {
            let msg = format!("qrun: cannot delete {}: {e}", log.display());
            Err(Error::fail(msg))
        }
        _ => Ok(log.with_extension("json")),
    }
}

/// Save the result of a task that is cancelled before it ran. Returns the path. The caller holds the
/// lock.
fn save_cancelled(t: &Task) -> Result<PathBuf> {
    let path = result_without_log(t)?;
    let since = t.enqueued.unwrap_or(t.created_at);
    let (word, exit) = CANCELLED;
    let fin = Finished {
        id: t.id,
        created_at: t.created_at,
        command: t.command.clone(),
        word: word.to_string(),
        exit,
        waited: secs_between(Some(since), Some(Utc::now())),
        ran: 0.0,
        reason: None,
        log: None,
        unsaved: None,
    };
    save_result(&path, t, &fin)?;
    Ok(path)
}

/// Why a job did not run that says it could not be recorded, if `t` is one. The daemon says only that it
/// ended with 125, which a job can do as well.
fn not_recorded(client: &Client, t: &Task) -> Result<Option<String>> {
    if t.state != State::Done(Outcome::Failed(Error::QRUN)) {
        return Ok(None);
    }
    let Some(output) = client.output(t)? else {
        // Collected before, and the daemon could not save that it removed it.
        let saved = read_meta(&log_file(t.created_at, t.id).with_extension("json"));
        return Ok(saved.and_then(|fin| fin.reason));
    };
    let mut text = vec![];
    // Such a job prints much less.
    let read = output.take(PIECE as u64).read_to_end(&mut text);
    read.map_err(|e| {
        Error::fail(format!(
            "qrun: cannot read the output of task {}: {e}",
            t.id
        ))
    })?;
    let text = String::from_utf8_lossy(&text);
    Ok(jobs::not_recorded(&text).map(|(place, error)| {
        let error = if error.is_empty() {
            error
        } else {
            format!(" ({})", fmt::one_line(&error))
        };
        // The process id is not named: this is saved, and read when another process may have it, or in another
        // container, where another process has it.
        fmt::one_line(&format!(
            "did not run, because it cannot be recorded in {place}{error}; if that directory was \
             deleted, wait until no job runs and stop the daemon with kill (its process id is in {}; if it \
             was started in another container, the number counts only there); the next command starts a new one",
            config::daemon_dir().join("pueue.pid").display()
        ))
    }))
}

/// Says that a task has ended although its log or its result could not be saved, for the reason in `e`. `log` is where
/// its output is, or `None` if it did not run.
fn unsaved(t: &Task, exit: i32, log: Option<&Path>, e: &Error) -> String {
    let (id, why) = (t.id, reason(e));
    match log {
        Some(log) => format!(
            "qrun: task {id} has run and ended (exit {exit}), but its log is not saved: {why}; do not run it again for \
             that: the output is in {}, and qrun wait {id} saves it once that is possible, for example once there is \
             room; if the output itself filled the disk, delete that file",
            fmt::plain(&log.display().to_string())
        ),
        None => format!(
            "qrun: task {id} has ended without a run (exit {exit}), but that is not saved: {why}; qrun wait {id} saves \
             it once that is possible"
        ),
    }
}

/// Why a job did not start. The system says the same of a directory that is missing and of a shell that is. `shell` is
/// whether there is a `/bin/sh`.
fn cannot_start(dir: &str, why: &str, shell: bool) -> String {
    let there = why == "No such file or directory" && Path::new(dir).is_dir();
    let dir = fmt::one_line(dir);
    match (there, shell) {
        // With both here it was the directory: it can be back by now, or the daemon does not see it.
        (false, _) | (true, true) => format!("cannot start in {dir}: {why}"),
        (true, false) => format!(
            "cannot start /bin/sh in {dir}: {why}; install a shell there, qrun starts every job with it"
        ),
    }
}

/// Save the log and metadata of a done task, then remove it from the daemon. If they cannot be saved, the task stays
/// there, and what is returned says so: how the job ended is known all the same. The caller holds the lock.
fn finalize(client: &Client, t: &Task) -> Result<Finished> {
    let State::Done(outcome) = &t.state else {
        return Err(Error::fail(format!("qrun: task {} is not done", t.id)));
    };
    let reason = match outcome {
        Outcome::NotStarted(why) => {
            let shell = Path::new("/bin/sh").exists();
            Some(cannot_start(&t.path, why, shell))
        }
        _ => not_recorded(client, t)?,
    };
    let (path, outcome) = match &reason {
        Some(why) => (result_without_log(t), Outcome::NotStarted(why.clone())),
        None => (save_output(client, t), outcome.clone()),
    };
    let ran = reason.is_none();
    let mut fin = Finished {
        id: t.id,
        created_at: t.created_at,
        command: t.command.clone(),
        word: outcome.word().to_string(),
        exit: outcome.exit_code(),
        waited: secs_between(t.enqueued, t.start),
        ran: secs_between(t.start, t.end),
        reason,
        log: path.as_ref().ok().filter(|_| ran).cloned(),
        unsaved: None,
    };
    if let Err(e) = path.and_then(|p| save_result(&p.with_extension("json"), t, &fin)) {
        let output = pueue::output_path(t);
        if ran && (fin.log.is_none() || output.exists()) {
            // It is all there still. A second copy would only take room, and deleting one of the two would not free it.
            if let Some(copy) = fin.log.replace(output) {
                let _ = fs::remove_file(copy);
            }
        }
        fin.unsaved = Some(unsaved(t, fin.exit, fin.log.as_deref(), &e));
        return Ok(fin);
    }
    match client.remove(t) {
        Err(e) if e.code == Error::DAEMON => return Err(e),
        // The result is saved. A task that stays behind in the daemon must not hide it.
        _ => {}
    }
    prune_logs();
    prune_tasks(client);
    Ok(fin)
}

fn read_meta(path: &Path) -> Option<Finished> {
    let v: Value = serde_json::from_str(&fs::read_to_string(path).ok()?).ok()?;
    Some(Finished {
        id: v.get("id")?.as_u64()?,
        created_at: v.get("created_at")?.as_str()?.parse().ok()?,
        command: v.get("command")?.as_str()?.to_string(),
        word: v.get("result")?.as_str()?.to_string(),
        exit: v.get("exit")?.as_i64()? as i32,
        waited: v.get("waited_s")?.as_f64()?,
        ran: v.get("ran_s")?.as_f64()?,
        // Not there in the result of an older qrun.
        reason: v.get("reason").and_then(Value::as_str).map(str::to_string),
        log: match v.get("log")? {
            Value::Null => None,
            log => Some(PathBuf::from(log.as_str()?)),
        },
        unsaved: None,
    })
}

/// The task id and the path of every saved log and result.
fn saved_files() -> impl Iterator<Item = (u64, PathBuf)> {
    let entries = fs::read_dir(config::log_dir()).into_iter().flatten();
    entries.flatten().filter_map(|e| {
        let id = saved_id(e.file_name().to_str()?)?;
        Some((id, e.path()))
    })
}

/// Where the log of the newest saved task with this id is, or would be: a task that was cancelled
/// before it ran has only a result.
fn newest_log_file(id: u64) -> Option<PathBuf> {
    saved_files()
        .filter(|(saved, _)| *saved == id)
        .map(|(_, p)| p.with_extension("log"))
        .max()
}

fn last_id() -> Option<u64> {
    let last = fs::read_to_string(config::last_id()).ok()?;
    last.parse().ok()
}

/// A number that no task has had. The file with the last one is enough for that; the live tasks and
/// the saved results count too, in case it was deleted. The caller holds the lock.
fn next_id(live: &[Task]) -> Result<u64> {
    let path = config::last_id();
    let used = live.iter().map(|t| t.id).chain(last_id());
    let used = used.chain(saved_files().map(|(id, _)| id));
    let used = used.filter(|id| *id < pueue::OTHERS);
    let id = used.max().map_or(0, |n: u64| n + 1);
    overwrite(&path, &id.to_string())
        .map_err(|e| Error::fail(format!("qrun: cannot write {}: {e}", path.display())))?;
    Ok(id)
}

/// Write a short text over the one in this file. If that fails, the old one is still there: the file is not
/// emptied first, as `fs::write` does. It is not replaced by a new file either, which would need the right to
/// create one and would belong to whoever runs this command, so that others could not write to it any more.
fn overwrite(path: &Path, text: &str) -> io::Result<()> {
    let mut options = File::options();
    let mut file = options
        .write(true)
        .create(true)
        .truncate(false)
        .open(path)?;
    // So few bytes are written in one piece or not at all.
    file.write_all(text.as_bytes())?;
    // Only something that is no number of a task was longer.
    file.set_len(text.len() as u64)
}

/// The saved result of the task with this id and creation time, or without a time, of the newest task
/// with this id.
fn saved_result(id: u64, created: Option<DateTime<Utc>>) -> Result<Finished> {
    let log = match created {
        Some(c) => Some(log_file(c, id)),
        None => newest_log_file(id),
    };
    log.and_then(|p| read_meta(&p.with_extension("json")))
        .filter(|fin| created.is_none_or(|c| c == fin.created_at))
        // The result of a task that ran is of no use once its log is gone.
        .filter(|fin| fin.log.as_ref().is_none_or(|p| p.exists()))
        .ok_or_else(|| {
            Error::fail(match daemon::unreadable_queues() {
                // A number that was never given was in no queue.
                Some(kept) if last_id().is_none_or(|last| id <= last) => format!(
                    "qrun: task {id} is gone and may have run: it was cancelled, already removed, or in a \
                     queue that could not be read, kept as {kept}"
                ),
                _ => format!("qrun: task {id} is gone (cancelled or already removed?)"),
            })
        })
}

/// The saved result of a task that was collected, where the error `e` says that no daemon can be asked:
/// that needs none. Otherwise `e`, because the task may still be in the queue. So may one that is saved as
/// cancelled, if the daemon went away before it was removed.
fn saved_without_daemon(id: u64, created: Option<DateTime<Utc>>, e: Error) -> Result<Finished> {
    if e.code != Error::DAEMON {
        return Err(e);
    }
    let saved = saved_result(id, created).ok();
    saved.filter(|fin| fin.word != CANCELLED.0).ok_or(e)
}

/// The start of a command, on one line.
pub fn short_command(command: &str) -> String {
    fmt::cell(command, COMMAND_WIDTH)
}

/// Says which task a saved result belongs to, since the caller has not seen it finish.
fn saved_line(fin: &Finished) -> String {
    format!(
        "qrun: saved result of task {}, created {}: {}",
        fin.id,
        fin.created_at
            .with_timezone(&Local)
            .format("%Y-%m-%d %H:%M:%S"),
        short_command(&fin.command)
    )
}

/// What an error says, for a line that begins with something else.
fn reason(e: &Error) -> &str {
    e.msg.trim_start_matches("qrun: ")
}

/// Do `step` on a daemon that `ensure` has seen running, and again if that daemon went away in the
/// meantime. The error of `ensure` is final. `step` may be cut off anywhere, so it has to be one that
/// can be repeated.
fn retry<T>(ensure: impl Fn() -> Result<()>, step: impl Fn() -> Result<T>) -> Result<T> {
    loop {
        ensure()?;
        match step() {
            Err(e) if e.code == Error::DAEMON => continue,
            r => return r,
        }
    }
}

fn ask<T>(client: &Client, step: impl Fn() -> Result<T>) -> Result<T> {
    retry(|| daemon::ready(client), step)
}

/// `ask` for a step that no other qrun process may interfere with by queueing or collecting a task.
fn ask_alone<T>(client: &Client, step: impl Fn() -> Result<T>) -> Result<T> {
    let lock = daemon::lock()?;
    retry(|| daemon::ensure(client, &lock), step)
}

/// How long `run` and `wait` may be silent before they say that they still wait. `None`: for ever, because
/// each line would make other agents look.
pub fn silence() -> Option<Duration> {
    config::gemini_cli().then_some(SILENCE)
}

/// Says from time to time that a wait goes on (docs/features/run.md, "Under Gemini CLI").
struct SignOfLife {
    every: Duration,
    /// When the wait began, or the last line was written.
    last: Instant,
}

impl SignOfLife {
    fn new(every: Duration) -> SignOfLife {
        let last = Instant::now();
        SignOfLife { every, last }
    }

    fn due(&self, now: Instant) -> bool {
        now.duration_since(self.last) >= self.every
    }

    /// Says where `t` stands, if that is due. If stderr takes nothing now, it stays due.
    fn show(&mut self, t: &Task, now: &Snapshot) {
        let at = Instant::now();
        if self.due(at) && out::stderr_unless_blocked(&still(t, now, Utc::now())) {
            self.last = at;
        }
    }
}

/// What a wait says about its unfinished task.
fn still(t: &Task, now: &Snapshot, at: DateTime<Utc>) -> String {
    let more = match t.start {
        Some(_) => format!(", {}", fmt::duration(secs_between(t.start, Some(at)))),
        None => ahead(t, now),
    };
    format!("qrun: task {} still {}{more}\n", t.id, t.state.word())
}

/// The error `e` that ends a wait for a task that this process has seen in the daemon: whoever reads only `e` takes the
/// job for lost, and starts it a second time. `ended` says that it has been seen to be done.
fn not_lost(e: Error, id: u64, ended: bool) -> Error {
    // The job of a container ends with process 1, as for `stopped::Line`.
    if std::process::id() == 1 {
        return e;
    }
    let state = match ended {
        true => "has ended",
        false => "may still run or have ended",
    };
    // The line about a full disk says it already.
    let result = match e.msg.contains(": qrun wait ID ") {
        true => String::new(),
        false => format!(": qrun wait {id} prints its result"),
    };
    let msg = format!(
        "{}; task {id} {state}, so do not run its command again{result}",
        e.msg
    );
    Error { msg, ..e }
}

/// Block until the task is done and return its result. `created` is the creation time of the task, if
/// it is known; it is filled in once the task has been seen in the daemon, so `None` afterwards means
/// that the result is an older, saved one. Silent for as long as `silence` says. `run` knows its task before
/// this and has a `stopped::Line` and a `Waiting` already; for `wait` they begin with the first look at the task.
/// With `waits`, as for these two, an error says what is known of the job. `cancel` knows more about it than this.
fn wait_for(
    client: &Client,
    id: u64,
    created: &mut Option<DateTime<Utc>>,
    silence: Option<Duration>,
    waits: bool,
) -> Result<Finished> {
    let told = |e, ended| match waits {
        true => not_lost(e, id, ended),
        false => e,
    };
    let mut sign = silence.map(SignOfLife::new);
    let (mut _line, mut _waiting) = (None, None);
    loop {
        // One question for each pause, so no `ask`: that would put another one before it.
        let now = match client.snapshot() {
            // With the lock, or an idle daemon could end itself before this look, and the next one again.
            Err(e) if e.code == Error::DAEMON => ask_alone(client, || client.snapshot()),
            now => now,
        };
        let now = now.map_err(|e| match created {
            Some(_) => told(e, false),
            None => e,
        })?;
        let is_it = |t: &&Task| t.id == id && created.is_none_or(|c| c == t.created_at);
        let task = now.tasks.iter().find(is_it);
        let seen = |e| match task {
            Some(t) => told(e, t.state.is_done()),
            None => e,
        };
        if !now.paused.is_empty() {
            daemon::ready(client).map_err(seen)?;
        } else {
            match task {
                Some(t) => {
                    if created.is_none() {
                        // Only `wait` has not had the lock yet, and could wait for nothing.
                        daemon::check_lock().map_err(seen)?;
                        // The line first: whoever sees that this process waits can count on it.
                        _line = Some(stopped::Line::of(id));
                        _waiting = Waiting::begin(id);
                    }
                    *created = Some(t.created_at);
                    if t.state.is_done() {
                        break;
                    }
                    if let Some(sign) = &mut sign {
                        sign.show(t, &now);
                    }
                }
                None => return saved_result(id, *created),
            }
        }
        std::thread::sleep(POLL);
    }
    // Several processes can wait for one task. The first collects it, the others find its result. If there is none,
    // the task is gone, and that error is complete.
    let collected = ask_alone(client, || match client.task(id)? {
        Some(t) if *created == Some(t.created_at) => finalize(client, &t).map(Ok),
        _ => Ok(saved_result(id, *created)),
    });
    collected.map_err(|e| told(e, true))?
}

fn color() -> bool {
    std::io::stdout().is_terminal() && std::env::var_os("NO_COLOR").is_none()
}

fn cannot_read(path: &Path, e: io::Error) -> Error {
    Error::fail(format!("qrun: cannot read {}: {e}", path.display()))
}

/// Print `first`, a header, the tail of the log and the final line. Returns the exit code, which is that
/// of the job also when something cannot be read, printed or saved.
fn report(first: String, fin: &Finished, tail: Option<usize>) -> i32 {
    // Before the rest, so that the result line stays the last one.
    if let Some(line) = &fin.unsaved {
        out::error(&Error::fail(line));
    }
    let open = |path: &Path| File::open(path);
    report_to(first, fin, tail, open, |t| out::stdout(t), out::error)
}

/// `report` with what it reads from and writes to. `print` is false if the reader went away.
fn report_to<R: Read + Seek>(
    first: String,
    fin: &Finished,
    tail: Option<usize>,
    open: impl Fn(&Path) -> io::Result<R>,
    print: impl Fn(&str) -> Result<bool>,
    error: impl Fn(&Error),
) -> i32 {
    if let Err(e) = print_report(first, fin, tail, open, print, &error) {
        error(&e);
    }
    fin.exit
}

fn print_report<R: Read + Seek>(
    first: String,
    fin: &Finished,
    tail: Option<usize>,
    open: impl Fn(&Path) -> io::Result<R>,
    print: impl Fn(&str) -> Result<bool>,
    error: impl Fn(&Error),
) -> Result<()> {
    let (ran, log) = match &fin.log {
        Some(p) => (
            fmt::duration(fin.ran),
            fmt::plain(&format!("log {}", p.display())),
        ),
        None => ("0s".to_string(), "no log".to_string()),
    };
    let mut last = format!(
        "qrun: task {} {} (exit {}), waited {}, ran {ran}, {log}",
        fin.id,
        fin.word,
        fin.exit,
        fmt::duration(fin.waited)
    );
    if color() {
        let c = if fin.exit == 0 { "32" } else { "31" };
        last = format!("\x1b[{c}m{last}\x1b[0m");
    }
    last.push('\n');

    let mut text = first;
    match (&fin.log, &fin.reason) {
        (None, Some(reason)) => {
            text += &format!("qrun: task {} {}\n", fin.id, fmt::plain(reason));
        }
        (None, None) => text += &Tail::default().header(),
        (Some(path), _) => {
            let around = [&text, &last].map(|t| tail::size(t)).iter().sum();
            let read = || {
                let mut file = open(path)?;
                let tail = Tail::of(&mut file, tail, around)?;
                Ok((tail.header(), tail.lines(file)?))
            };
            match read() {
                // The result is known all the same.
                Err(e) => error(&cannot_read(path, e)),
                Ok((header, lines)) => {
                    text += &header;
                    for line in lines {
                        let line = match line {
                            Ok(line) => line,
                            Err(e) => {
                                if !print(&text)? {
                                    return Ok(());
                                }
                                text.clear();
                                error(&cannot_read(path, e));
                                break;
                            }
                        };
                        text += &format!("{line}\n");
                        if text.len() >= PIECE {
                            if !print(&text)? {
                                return Ok(());
                            }
                            text.clear();
                        }
                    }
                }
            }
        }
    }
    print(&(text + &last))?;
    Ok(())
}

pub struct Queued {
    pub id: u64,
    pub created_at: DateTime<Utc>,
    /// What to say about it on stderr.
    note: String,
    /// Says that the job this process runs in waits for the task.
    wait: Option<Wait>,
    /// Says that somebody waits for the task.
    waiting: Option<Waiting>,
}

/// A new task that the daemon has, but could not save. It outlives a try to take it back that was cut off.
struct Unsaved {
    /// Why it was not saved.
    refused: Error,
    /// Whether an earlier try was cut off. Then the daemon may have started the task and forgotten it.
    cut_off: bool,
    /// The task had not started when it was last seen, and could not start before this time.
    held_until: Option<DateTime<Utc>>,
}

/// Whether the daemon did what it was asked for, or refused. An error if there is no answer.
fn accepted(answer: Result<()>) -> Result<bool> {
    match answer {
        Err(e) if e.code == Error::DAEMON => Err(e),
        answer => Ok(answer.is_ok()),
    }
}

/// Whether a task that was held until then cannot have started yet.
fn still_held(until: Option<DateTime<Utc>>) -> bool {
    until.is_some_and(|until| Utc::now() < until)
}

/// Keep a task that was not started when it was looked at from starting, and look at it again with `find`.
/// `None` if it is not held: it has started all the same, or the time is over already.
fn hold(
    client: &Client,
    t: &Task,
    find: impl Fn() -> Result<Option<Task>>,
) -> Result<Option<Task>> {
    // Refused for one that has started, which the next look shows.
    accepted(client.stash(t, STASHED))?;
    let held = find()?.filter(|t| still_held(t.held_until));
    if held.is_none() {
        std::thread::sleep(Duration::from_millis(20));
    }
    Ok(held)
}

/// Whether the task with this mark is in the queue file, where the next daemon finds it. `None` if the file
/// cannot be read.
fn in_queue_file(mark: &str) -> Option<bool> {
    match fs::read(config::daemon_dir().join("state.json")) {
        Ok(text) => Some(text.windows(mark.len()).any(|w| w == mark.as_bytes())),
        Err(e) => (e.kind() == ErrorKind::NotFound).then_some(false),
    }
}

/// See to it that the next daemon has a task that this one has. The error says why it cannot be saved.
fn keep(client: &Client, t: &Task) -> Result<()> {
    // Another label may be a word that is in the file anyway.
    let label = t.label.as_deref().filter(|l| pueue::number(l).is_some());
    match label.and_then(in_queue_file) {
        Some(true) => Ok(()),
        _ => client.save(),
    }
}

/// The error for a job that has not run and will not.
fn not_queued(why: &str) -> Error {
    Error::fail(format!("qrun: not queued: {why}"))
}

/// For a folder that is another one where the daemon runs.
fn other_folder(dir: &str) -> Error {
    let dir = fmt::cell(dir, DIR_WIDTH);
    not_queued(&format!(
        "the daemon runs outside of this container or sandbox, or in another one, where {dir} is not this folder: run \
         this from a folder that both have at the same path, or set another QRUN_HOME (its jobs can overlap those of this queue)"
    ))
}

/// The error for a job of which that is not certain.
fn may_have_run(why: &str) -> Error {
    Error::fail(format!(
        "qrun: the job may have run, or may run later (then qrun status --json shows it): {why}"
    ))
}

/// What became of a task that was to be taken back.
enum Fate {
    /// It has started all the same, so it is queued like any other.
    Queued,
    /// It has not run and will not.
    Never,
    Unknown,
}

/// See to it that a task that the daemon could not save never runs. pueue puts a task into its queue before
/// it saves that.
///
/// pueue removes a task that has ended as well, and does not say so. So the task is stashed first, and what
/// counts is the time: as long as it is held, it has not started. If this process dies, the daemon queues
/// the task again by itself, and an identical command would attach to it.
fn take_back(
    client: &Client,
    own: impl Fn(&Task) -> bool,
    mark: &str,
    task: &mut Unsaved,
) -> Result<Fate> {
    let find = || Ok(client.status()?.into_iter().find(&own));
    let mut seen = std::mem::replace(&mut task.cut_off, true);
    let mut removed = true;
    loop {
        match find()? {
            // Refused for another reason, before it was in the queue.
            None if !seen => return Ok(Fate::Never),
            Some(t) if matches!(t.state, State::Queued | State::Stashed) => {
                seen = true;
                // Refused although it has not started. It may start later.
                if !removed {
                    return Ok(Fate::Unknown);
                }
                let Some(t) = hold(client, &t, find)? else {
                    continue;
                };
                task.held_until = t.held_until;
                // Also refused if it cannot be saved, but then the task is gone.
                removed = accepted(client.remove(&t))?;
            }
            // If its start is not in the queue file, the daemon is about to end, and forgets the task.
            Some(_) if in_queue_file(mark) == Some(true) => return Ok(Fate::Queued),
            Some(_) => return Ok(Fate::Unknown),
            // Another change may have had it saved, and its removal may not be.
            None => {
                let never = still_held(task.held_until)
                    && (in_queue_file(mark) == Some(false) || accepted(client.save())?);
                return Ok(if never { Fate::Never } else { Fate::Unknown });
            }
        }
    }
}

/// The newest finished task with the command, directory and group of `t` that is still in the daemon, so
/// that nobody has read its result. `None` if a newer one has been collected.
fn unread<'a>(t: &Task, now: &'a Snapshot) -> Option<&'a Task> {
    let done = now
        .tasks
        .iter()
        .filter(|o| o.state.is_done() && o.id != t.id);
    let same = done.filter(|o| o.group == t.group && o.path == t.path && o.command == t.command);
    let newest = same.max_by_key(|o| o.created_at)?;
    // The names sort by creation. Its own is there if it was saved and could not be removed.
    let from = log_file(newest.created_at, newest.id).with_extension("json");
    let collected = |path: PathBuf| {
        let result = fs::read_to_string(path).ok();
        let result = result.and_then(|s| serde_json::from_str::<Value>(&s).ok());
        result.is_some_and(|v| {
            v["group"] == t.group
                && v["dir"] == t.path
                && v["command"] == t.command
                // It never ran, so it says nothing newer.
                && v["result"] != CANCELLED.0
        })
    };
    let mut saved = saved_files().map(|(_, path)| path);
    let read = saved.any(|p| p.extension() == from.extension() && p >= from && collected(p));
    (!read).then_some(newest)
}

/// `, N ahead`, or nothing for a task that has started or starts at once.
fn ahead(t: &Task, now: &Snapshot) -> String {
    let ahead = now.ahead(t).map(|n| format!(", {n} ahead"));
    ahead.unwrap_or_default()
}

/// What `run` and `submit` say about the task they have queued or attached to.
fn note(t: &Task, attached: bool, now: &Snapshot) -> String {
    let since = |time| fmt::duration(secs_between(time, Some(Utc::now())));
    let id = t.id;
    let ahead = ahead(t, now);
    match t.start {
        Some(_) if attached => format!(
            "qrun: identical command already running for {}, attached to task {id}; may miss \
             edits since it began\n",
            since(t.start)
        ),
        None if attached => {
            format!("qrun: identical command already queued, attached to task {id}{ahead}\n")
        }
        _ => {
            let group = fmt::cell(&t.group, COMMAND_WIDTH);
            let mut note = format!("qrun: queued task {id} in group {group}{ahead}\n");
            if let Some(Task { id, end, .. }) = unread(t, now) {
                note += &format!(
                    "qrun: task {id}, the same command, finished {} ago; qrun wait {id} prints its \
                     result\n",
                    since(*end)
                );
            }
            note
        }
    }
}

/// An error if this command runs in a job and must not wait (docs/features/run.md, "Inside a job"): for
/// `task`, or without one for a new task in `group`. Only `run` gives a group; its `task` is the same
/// command. The line says what can be done instead, and never to run what is queued or running already.
fn check_in_job(
    holders: &Holders,
    group: Option<&str>,
    task: Option<&Task>,
    now: &Snapshot,
    lock: &Lock,
) -> Result<()> {
    let target = match (task, group) {
        (Some(t), _) => Target::Task(t.id),
        (None, Some(group)) => Target::New(group),
        (None, None) => return Ok(()),
    };
    let job = holders.job();
    let circle = job.and_then(|job| {
        let id = deadlock::in_the_way(job, target, now, lock)?;
        (id != job).then_some((id, job))
    });
    let holder = match (group, task) {
        (Some(group), _) => holders.of_group(group, &now.tasks),
        (None, Some(t)) => holders.of_task(t, &now.tasks),
        (None, None) => None,
    };
    let place = |t: &Task, whose: &str| {
        let (id, group) = (t.id, fmt::cell(&t.group, COMMAND_WIDTH));
        format!("task {id}, {whose}, already holds a place in group {group}")
    };
    let (why, instead) = match (circle, holder) {
        (Some((id, job)), _) => (
            format!(
                "task {id} waits for task {job}, the job this command runs in, and they could wait \
                 for each other for ever"
            ),
            "run this command without qrun",
        ),
        (None, Some(t)) if Some(t.id) == job => (
            place(t, "the job this command runs in"),
            "run this command without qrun",
        ),
        // As far as is known here, that job goes on meanwhile, so the two would overlap without qrun.
        (None, Some(t)) => (
            place(t, "which the job of this command was queued from"),
            "queue this command with qrun submit, which does not wait",
        ),
        (None, None) => return Ok(()),
    };
    let instead = match task {
        None => instead.to_string(),
        Some(t) => {
            let (id, state) = (t.id, t.state.word());
            let what = match group {
                Some(_) => format!("the same command is already task {id}, still {state}"),
                None => format!("task {id} is still {state}"),
            };
            format!("{what}: once this job has ended, qrun wait {id} prints its result")
        }
    };
    Err(Error::fail(format!("qrun: {why}; {instead}")))
}

/// Queue a command, or attach to an identical one that is already queued or running. With `waits`, the
/// caller is going to wait for it, which is refused where that would never end.
fn queue(
    client: &Client,
    group: &str,
    dir: Option<&Path>,
    cmd: &[String],
    waits: bool,
) -> Result<Queued> {
    let dir = match dir {
        Some(d) => d.to_path_buf(),
        None => std::env::current_dir()
            .map_err(|e| Error::fail(format!("qrun: no current directory: {e}")))?,
    };
    let bad_dir = |dir: &Path, e| {
        let dir = fmt::cell(&dir.to_string_lossy(), DIR_WIDTH);
        Error::fail(format!("qrun: bad directory {dir}: {e}"))
    };
    let bad = |e| bad_dir(&dir, e);
    // The `.` can be looked up only in a directory that may be entered.
    fs::metadata(dir.join(".")).map_err(bad)?;
    let dir = dir.canonicalize().map_err(bad)?;
    let Some(dir_s) = dir.to_str().map(String::from) else {
        let why = "no job can start there, because the path is not UTF-8; rename that folder";
        // As it is without links, because that is the folder to rename.
        return Err(bad_dir(&dir, io::Error::other(why)));
    };
    let line = quote::join(cmd);
    // Before anything is locked or started.
    let input = input::look(libc::STDIN_FILENO);
    if input == Input::Whole {
        return Err(not_queued(
            "a job gets no input, but this command was given some: put a script into a file and run that, or add \
             </dev/null if the input is not for the job",
        ));
    }

    // Both before the lock, because they can take seconds.
    let project = Project::of(&dir);
    let config = config::config_path().map_err(Error::fail)?;
    // Held until the task is queued: two processes must not both start a daemon, nor both miss each
    // other's identical task.
    let lock = daemon::lock()?;
    daemon::check_sandbox(&config::daemon_dir())?;
    // After the lock: with a home folder that may not be entered, it is the queue that cannot be reached.
    let limit = Config::read(&config).map_err(Error::fail)?.limit(group);
    // Whether a daemon was asked to queue our own task, and whether one that was asked has gone away with it.
    // Nobody can tell then whether the task has run.
    let (asked, lost) = (Cell::new(false), Cell::new(false));
    let ensure = || {
        daemon::ensure_for_job(client, &lock, waits).map_err(|e| match asked.get() {
            true => may_have_run(&format!(
                "it was given to the daemon, which cannot be asked about it now: {}",
                reason(&e)
            )),
            false => e,
        })
    };
    // For an error that ends this command before the task is queued again.
    let if_lost = |e: Error| match lost.get() {
        true if e.code != Error::DAEMON => may_have_run(&format!(
            "the daemon that was asked for it no longer has it, and it could not be queued \
             again: {}",
            reason(&e)
        )),
        _ => e,
    };
    let refused = |e: Error| match lost.get() || e.code == Error::DAEMON {
        true => if_lost(e),
        false => not_queued(reason(&e)),
    };
    // Tells our own task from an identical one.
    let now = Utc::now().timestamp_nanos_opt().unwrap_or_default();
    let mark = format!("{}{}-{now}", pueue::MARK, std::process::id());
    let own = |t: &Task| t.label.as_ref().is_some_and(|l| l.ends_with(&mark));
    let holders = Holders::of_this_process();
    let job = holders.job().filter(|_| waits);
    let ours = || {
        let now = client.snapshot()?;
        let t = now.tasks.iter().find(|t| own(t));
        let t = t.ok_or_else(|| Error::fail("qrun: the task vanished after queueing"))?;
        Ok(Queued {
            id: t.id,
            created_at: t.created_at,
            note: note(t, false, &now),
            wait: None,
            waiting: None,
        })
    };
    let undo = |task: &mut Unsaved| match take_back(client, own, &mark, task)? {
        Fate::Queued => ours(),
        Fate::Never => Err(refused(Error::fail(reason(&task.refused)))),
        Fate::Unknown => Err(may_have_run(&format!(
            "the daemon refused it, and it could not be taken back for certain: {}",
            reason(&task.refused)
        ))),
    };
    let note_project = |id| project.iter().for_each(|p| p.note(id));
    let unsaved = RefCell::new(None);
    let other_system = Cell::new(false);
    let mut queued = retry(ensure, || {
        if let Some(task) = &mut *unsaved.borrow_mut() {
            return undo(task);
        }
        let mut now = client.snapshot()?;
        let tasks = &now.tasks;
        // Our own is there if the daemon queued it and went away before it said so.
        let ours_there = tasks.iter().find(|t| own(t));
        if asked.get() && ours_there.is_none() {
            lost.set(true);
        }
        if ours_there.is_none() {
            match jobs::files(&config::daemon_dir(), &dir) {
                Ok(Files::OtherFolder) => return Err(if_lost(other_folder(&dir_s))),
                Ok(files) => other_system.set(files == Files::OtherSystem),
                Err(e) => {
                    let dir = fmt::cell(&dir_s, DIR_WIDTH);
                    let why = format!("the daemon did not say whether {dir} is this folder there ({e}); try again");
                    return Err(if_lost(not_queued(&why)));
                }
            }
        }
        client.set_limit(group, limit).map_err(refused)?;
        now.groups.insert(group.to_string(), limit as usize);
        let identical = |t: &Task| {
            !t.state.is_done() && t.group == group && t.path == dir_s && t.command == line
        };
        let found = ours_there.or_else(|| tasks.iter().find(|t| identical(t)));
        // Without this, a task that was not saved is lost with the daemon.
        let kept = match (found, found.map_or(Ok(()), |t| keep(client, t))) {
            // Left behind by a command that died while it took the task back.
            (Some(t), Err(e)) if !own(t) && e.code != Error::DAEMON => {
                return Err(may_have_run(&format!(
                    "the same command is already {}, but the daemon could not save that: {}",
                    t.state.word(),
                    reason(&e)
                )));
            }
            (Some(t), Err(e)) if !own(t) => return Err(e),
            (_, kept) => kept,
        };
        if waits && !found.is_some_and(own) {
            check_in_job(&holders, Some(group), found, &now, &lock).map_err(if_lost)?;
        }
        let saved = match found {
            Some(t) if kept.is_ok() => {
                // An older qrun may have queued it.
                note_project(t.id);
                return Ok(Queued {
                    id: t.id,
                    created_at: t.created_at,
                    note: note(t, !own(t), &now),
                    wait: None,
                    waiting: None,
                });
            }
            Some(_) => kept,
            None => {
                let id = next_id(tasks).map_err(if_lost)?;
                let label = pueue::label(id, &mark);
                let holders = holders.for_task(&label, tasks);
                waited::expect(id);
                note_project(id);
                asked.set(true);
                client.add(group, &dir_s, &line, &label, holders)
            }
        };
        match saved {
            Err(refused) if refused.code != Error::DAEMON => {
                let task = Unsaved {
                    refused,
                    cut_off: false,
                    held_until: None,
                };
                undo(unsaved.borrow_mut().insert(task))
            }
            saved => saved.and_then(|()| ours()),
        }
    })?;
    if other_system.get() {
        queued.note += "qrun: the daemon runs outside of this container or sandbox, or in another one: the job sees this \
                        folder, but the programs and other files there\n";
    }
    if input == Input::Fed {
        queued.note +=
            "qrun: the job does not get the input that waits here: a script goes into a file; \
                        </dev/null if it is not for the job\n";
    }
    queued.wait = job.and_then(|job| Wait::begin(job, queued.id, &lock));
    if waits {
        queued.waiting = Waiting::begin(queued.id);
    }
    // It can ask launchd, and nobody has to wait for that.
    drop(lock);
    queued.note += &daemon::outside_login();
    Ok(queued)
}

/// `silence` is for `wait_for`.
pub fn run(
    group: &str,
    tail: Option<usize>,
    dir: Option<&Path>,
    cmd: &[String],
    silence: Option<Duration>,
) -> Result<i32> {
    let client = Client::new();
    let q = queue(&client, group, dir, cmd, true)?;
    // Before the note: if that cannot be written now, it blocks.
    let line = stopped::Line::of(q.id);
    if let Err(e) = out::stderr(&q.note) {
        out::error(&e);
    }
    let fin = wait_for(&client, q.id, &mut Some(q.created_at), silence, true)?;
    drop(q);
    // From here on the job has ended for certain, and the caller gets its result.
    drop(line);
    Ok(report(String::new(), &fin, tail))
}

pub fn submit(group: &str, dir: Option<&Path>, cmd: &[String]) -> Result<i32> {
    let client = Client::new();
    let q = queue(&client, group, dir, cmd, false)?;
    let noted = out::stderr(&q.note);
    out::stdout(format!("{}\n", q.id))?;
    noted?;
    Ok(0)
}

/// An error if this process runs in a job and a wait for the task would never end. Otherwise the wait
/// is written down, for the same question in other jobs.
fn check_wait(client: &Client, id: u64) -> Result<Option<Wait>> {
    let holders = Holders::of_this_process();
    if holders.is_empty() {
        return Ok(None);
    }
    let lock = daemon::lock()?;
    let now = retry(|| daemon::ensure(client, &lock), || client.snapshot())?;
    // Once is enough: a group that is not held now will not be held later, and a circle is closed by
    // the last wait in it.
    let task = now.tasks.iter().find(|t| t.id == id);
    check_in_job(&holders, None, task, &now, &lock)?;
    Ok(holders.job().and_then(|job| Wait::begin(job, id, &lock)))
}

/// `silence` is for `wait_for`.
pub fn wait(id: u64, tail: Option<usize>, silence: Option<Duration>) -> Result<i32> {
    let client = Client::new();
    let mut created = None;
    let live = check_wait(&client, id)
        .and_then(|_going_on| wait_for(&client, id, &mut created, silence, true));
    let fin = live.or_else(|e| saved_without_daemon(id, created, e))?;
    let first = match created {
        None => saved_line(&fin) + "\n",
        Some(_) => String::new(),
    };
    Ok(report(first, &fin, tail))
}

fn home_short(p: &str) -> String {
    let home = config::home();
    match Path::new(p).strip_prefix(&home) {
        Ok(rest) if !home.as_os_str().is_empty() => format!("~/{}", rest.display())
            .trim_end_matches('/')
            .to_string(),
        _ => p.to_string(),
    }
}

/// How long a task has waited for its turn, and how long it has run, in seconds.
fn times(t: &Task, now: DateTime<Utc>) -> (f64, f64) {
    match t.state {
        State::Running | State::Paused => (
            secs_between(t.enqueued, t.start),
            secs_between(t.start, Some(now)),
        ),
        _ => (secs_between(t.enqueued, Some(now)), 0.0),
    }
}

/// The tasks that `status` shows.
pub fn unfinished(tasks: Vec<Task>) -> Vec<Task> {
    tasks.into_iter().filter(|t| !t.state.is_done()).collect()
}

/// How wide the project and the directory are, with so many columns `left` for both. The directory gives way
/// first, and neither falls below `SHARE_LEAST`.
fn shares(project: usize, dir: usize, left: usize) -> (usize, usize) {
    let rest = |of: usize| left.saturating_sub(of).max(SHARE_LEAST);
    let dir = dir.min(rest(project));
    (project.min(rest(dir)), dir)
}

/// The table of `status` for a window of so many columns: a header, and a line for each task. Whether somebody
/// waits is looked up after the look at the tasks, so a wait that has begun or ended by itself since then leaves
/// no mark.
pub fn table(tasks: &[Task], projects: &Projects, now: DateTime<Utc>, window: usize) -> String {
    if tasks.is_empty() {
        return "qrun: queue empty\n".to_string();
    }
    struct Row<'a> {
        id: String,
        group: &'a str,
        waited: String,
        ran: String,
        project: &'a str,
        /// As `fmt::cell_path` takes it.
        dir: (String, String),
        mark: &'a str,
    }
    let row = |t| -> Row {
        let (waited, ran) = times(t, now);
        let (project, folder, below) = projects
            .place(t.id, &t.path)
            .unwrap_or_else(|| ("-", String::new(), home_short(&t.path)));
        Row {
            id: t.id.to_string(),
            group: &t.group,
            waited: fmt::duration(waited),
            ran: match t.state {
                State::Running | State::Paused => fmt::duration(ran),
                _ => "-".into(),
            },
            project,
            dir: (folder, below),
            mark: if waited::nobody_waits(t.id) {
                NOBODY_WAITS
            } else {
                ""
            },
        }
    };
    let rows: Vec<Row> = tasks.iter().map(row).collect();
    let widest = |least: usize, width: &dyn Fn(&Row) -> usize| {
        rows.iter().map(width).max().unwrap_or(0).max(least)
    };
    let id = widest(4, &|r| r.id.len());
    let group = widest(5, &|r| fmt::columns(r.group)).min(8);
    let waited = widest(6, &|r| r.waited.len());
    let ran = widest(6, &|r| r.ran.len());
    let mark = widest(0, &|r| r.mark.len());
    let project = widest(7, &|r| fmt::columns(r.project)).min(PROJECT_MOST);
    let dir = widest(3, &|r| fmt::columns(&fmt::path(&r.dir.0, &r.dir.1))).min(DIR_MOST);
    // Seven spaces between the columns, and two that `--watch` needs for a cut line.
    let others = id + group + STATE_WIDTH + waited + ran + mark + COMMAND_LEAST + 7 + 2;
    let (project, dir) = shares(project, dir, window.saturating_sub(others));
    let line = |cells: [&str; 7], rest: &str| {
        let [i, g, s, w, r, p, d] = cells;
        format!("{i:>id$} {g} {s:<STATE_WIDTH$} {w:>waited$} {r:>ran$} {p} {d} {rest}\n")
    };
    let cell = fmt::cell_start;
    let mut text = line(
        [
            "ID",
            &cell("GROUP", group),
            "STATE",
            "WAITED",
            "RAN",
            &cell("PROJECT", project),
            &cell("DIR", dir),
        ],
        "COMMAND",
    );
    for (t, r) in tasks.iter().zip(&rows) {
        text += &line(
            [
                &r.id,
                &cell(r.group, group),
                t.state.word(),
                &r.waited,
                &r.ran,
                &cell(r.project, project),
                &fmt::cell_path(&r.dir.0, &r.dir.1, dir),
            ],
            &format!("{}{}", r.mark, short_command(&t.command)),
        );
    }
    text
}

pub fn status(json_out: bool) -> Result<i32> {
    let client = Client::new();
    let tasks = unfinished(ask(&client, || client.status())?);
    let now = Utc::now();
    if json_out {
        let arr: Vec<Value> = tasks
            .iter()
            .map(|t| {
                let (waited, ran) = times(t, now);
                json!({"id": t.id, "group": t.group, "state": t.state.word(),
                "waited_s": waited, "ran_s": ran, "dir": t.path, "command": t.command})
            })
            .collect();
        out::stdout(format!("{}\n", Value::Array(arr)))?;
        return Ok(0);
    }
    let last = status_last::path();
    let shown = Shown::new(&tasks, now);
    // Gemini CLI gives a terminal to every command that its agent runs.
    let terminal = io::stdout().is_terminal() && !config::gemini_cli();
    if let Some(ago) = shown.repeats(Shown::load(&last).as_ref(), terminal) {
        out::stdout(format!(
            "qrun: {}, no change since {} ago; do not poll, a wait returns when its task is done\n",
            shown.counts(),
            fmt::duration(ago)
        ))?;
        return Ok(0);
    }
    // What nobody has seen is not repeated.
    let mut projects = Projects::default();
    projects.read(&tasks);
    if out::stdout(table(&tasks, &projects, now, Size::now().columns))? {
        shown.save(&last);
    }
    Ok(0)
}

/// What `log` says about a task that has not ended. Its copy never grows, so whoever looks at it twice would
/// take the job for hung.
fn unfinished_line(t: &Task) -> String {
    let copy = match t.state {
        State::Running | State::Paused => "; this is a copy of its output so far",
        _ => "",
    };
    format!("qrun: task {} is still {}{copy}\n", t.id, t.state.word())
}

pub fn log(id: u64, print: bool) -> Result<i32> {
    let client = Client::new();
    let none = || Error::fail(format!("qrun: no log for task {id}"));
    let (path, saved, unfinished) = ask_alone(&client, || loop {
        let path = match client.task(id)? {
            // What the daemon has as its output is a text of pueue.
            Some(t) if matches!(t.state, State::Done(Outcome::NotStarted(_))) => return Err(none()),
            Some(t) if not_recorded(&client, &t)?.is_some() => return Err(none()),
            // Not yet collected: all of its output.
            Some(t) => match &t.state {
                State::Done(outcome) => {
                    let path = save_output(&client, &t).map_err(|e| {
                        let output = pueue::output_path(&t);
                        Error::fail(unsaved(&t, outcome.exit_code(), Some(&output), &e))
                    })?;
                    return Ok((path, None, None));
                }
                // A live task: snapshot what it has printed so far.
                _ => save_output(&client, &t)?,
            },
            None => {
                let path = newest_log_file(id)
                    .filter(|p| p.exists())
                    .ok_or_else(none)?;
                let saved = read_meta(&path.with_extension("json"));
                return Ok((path, saved, None));
            }
        };
        // Asked again after the copy. If the job has ended meanwhile, the copy may lack its last output, and
        // is made once more.
        if let Some(t) = client.task(id)?.filter(|t| !t.state.is_done()) {
            return Ok((path, None, Some(t)));
        }
    })
    .or_else(|e| {
        let fin = saved_without_daemon(id, None, e)?;
        Ok((fin.log.clone().ok_or_else(none)?, Some(fin), None))
    })?;
    if let Some(t) = unfinished {
        // What was asked for is the log: it comes with the same exit code when this cannot be written.
        out::stderr_unless_blocked(&unfinished_line(&t));
    }
    let line = saved.map(|fin| saved_line(&fin) + "\n").unwrap_or_default();
    if print {
        let mut log = File::open(&path).map_err(|e| cannot_read(&path, e))?;
        let mut piece = vec![0; PIECE];
        out::stdout(line)?;
        loop {
            let read = log.read(&mut piece).map_err(|e| cannot_read(&path, e))?;
            if read == 0 || !out::stdout(&piece[..read])? {
                break;
            }
        }
    } else {
        let noted = out::stderr(line);
        out::stdout(format!("{}\n", path.display()))?;
        noted?;
    }
    Ok(0)
}

/// What `stop` has done so far. It outlives a try that was cut off.
#[derive(Default)]
struct Stopping {
    /// The creation time of the task, once it has been seen.
    created: Option<DateTime<Utc>>,
    /// The saved result of a task that is about to be removed.
    saved: Option<PathBuf>,
    /// Whether the job was stopped to be ended, or the daemon was told to kill it and did not refuse.
    killed: bool,
    /// The queued task, once the daemon was asked to hold it.
    stashed: Option<Task>,
    /// The task had not started when it was last seen, and could not start before this time.
    held_until: Option<DateTime<Utc>>,
}

/// End what a running job has started, also in a process group of its own, which the daemon does not end
/// with it. The job's first process stays for the daemon to kill. `None` if the job was not found: it has
/// ended by now, or could not record itself.
fn end_rest(client: &Client, t: &Task) -> Result<Option<Running>> {
    let worker = t.worker.as_deref().unwrap_or_default();
    let deadline = Instant::now() + RECORD_LIMIT;
    // A `cancel` in the job itself would be stopped with it. Such a job has recorded itself long ago.
    let is = |name, value: &str| std::env::var(name).is_ok_and(|v| v == value);
    let mut stopped = is("PUEUE_GROUP", &t.group) && is("PUEUE_WORKER_ID", worker);
    loop {
        // Not asked after the look: what was found is used, however long the daemon takes to answer.
        let late = Instant::now() > deadline;
        let job = Running::at(&config::daemon_dir(), &t.group, worker);
        // Asked after that: if the task still runs, no later one has taken its place in the group.
        let now = client.task(t.id)?;
        let runs = |n: &Task| {
            matches!(n.state, State::Running | State::Paused)
                && (n.created_at, n.start) == (t.created_at, t.start)
        };
        if !now.as_ref().is_some_and(runs) {
            return Ok(None);
        }
        if let Some(job) = job {
            job.end_rest();
            return Ok(Some(job));
        }
        if late && stopped {
            return Ok(None);
        }
        if late {
            // It could still record itself and start something before it is killed. Once it is stopped it
            // cannot, and one more look tells whether it has.
            match client.pause(t) {
                Err(e) if e.code == Error::DAEMON => return Err(e),
                _ => stopped = true,
            }
            continue;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// Remove a task that has not started, after its result has been saved, or kill one that runs. The
/// caller holds the lock, so nobody else collects the task meanwhile, but it can start or end at
/// any time. So it is held before it is removed, as in `take_back`.
fn stop(client: &Client, id: u64, so_far: &mut Stopping) -> Result<()> {
    let mut refused: Option<(State, Error)> = None;
    loop {
        // Asked before the look at the task, so that little time is left for it to start before its removal.
        let saves = match client.save() {
            Err(e) if e.code == Error::DAEMON => return Err(e),
            saves => saves,
        };
        let t = match (client.task(id)?, so_far.created) {
            (Some(t), None) => t,
            (Some(t), Some(c)) if t.created_at == c => t,
            (None, None) => return Err(Error::fail(format!("qrun: no task {id}"))),
            // Removed, but the daemon did not say so: it went away, or could not save that. Then the next
            // daemon has the task again.
            _ => {
                let Some(path) = &so_far.saved else {
                    return Ok(());
                };
                let never_ran = still_held(so_far.held_until);
                let saves = match client.save() {
                    Err(e) if e.code == Error::DAEMON => return Err(e),
                    saves => saves,
                };
                if !never_ran || saves.is_err() {
                    // A waiter must not say either that it is cancelled.
                    let _ = fs::remove_file(path);
                }
                if !never_ran {
                    return Err(Error::fail(format!(
                        "qrun: task {id} may have run, or may run later (then qrun status --json shows it): it is \
                         gone, and its removal took too long to be certain"
                    )));
                }
                return saves.map_err(|e| {
                    Error::fail(format!(
                        "qrun: task {id} is cancelled, but the daemon could not save that: {}; if it \
                         ends before it can, the task is queued again and runs (qrun status --json shows it)",
                        reason(&e)
                    ))
                });
            }
        };
        so_far.created = Some(t.created_at);
        if let Some(path) = so_far.saved.take() {
            // The task is still there, so what this file says is not true.
            let _ = fs::remove_file(path);
        }
        match refused {
            Some((state, e)) if state == t.state => return Err(e),
            _ => {}
        }
        let done = match t.state {
            State::Done(_) => return Ok(()),
            State::Running | State::Paused => {
                // Between the two the job is stopped.
                let _whole = Uninterrupted::new();
                let job = end_rest(client, &t)?;
                // On macOS all of the job can have been ended by that. Then the daemon refuses to kill it, and it was
                // ended here all the same.
                so_far.killed |= job.is_some();
                let killed = client.kill(&t);
                if let (Err(_), Some(job)) = (&killed, job) {
                    job.end_first();
                }
                // One that was cut off may have reached the daemon.
                so_far.killed |= !matches!(&killed, Err(e) if e.code != Error::DAEMON);
                killed
            }
            State::Queued | State::Stashed => {
                saves.map_err(|e| {
                    // One that is held here is given back.
                    let state = so_far.stashed.as_ref().map_or(&t.state, |t| &t.state);
                    Error::fail(format!(
                        "qrun: task {id} is not cancelled, it is still {}: {}",
                        state.word(),
                        reason(&e)
                    ))
                })?;
                so_far.saved = Some(save_cancelled(&t)?);
                if t.state == State::Queued {
                    so_far.stashed = Some(t.clone());
                }
                let same = |now: &Task| now.created_at == t.created_at;
                let find = || Ok(client.task(id)?.filter(same));
                let Some(held) = hold(client, &t, find)? else {
                    continue;
                };
                so_far.held_until = held.held_until;
                match client.remove(&held) {
                    // It may have started and ended before that. The next look says what is known.
                    Ok(()) if !still_held(held.held_until) => continue,
                    Err(e) if e.code != Error::DAEMON => {
                        refused = Some((held.state, e));
                        continue;
                    }
                    r => return r,
                }
            }
        };
        match done {
            // The task may have started or ended since it was looked at.
            Err(e) if e.code != Error::DAEMON => refused = Some((t.state, e)),
            r => return r,
        }
    }
}

/// Says that the jobs which the cancelled one waited for go on. They are not ended with it, because
/// somebody else may wait for them too, and a wait of an older qrun cannot be seen.
fn left_lines(tasks: &[Task], waited_for: &BTreeSet<u64>) -> String {
    let left = |t: &&Task| waited_for.contains(&t.id) && !t.state.is_done();
    let line = |t: &Task| {
        format!(
            "qrun: task {id}, which it waited for, is still {} (qrun cancel {id} ends it): {}\n",
            t.state.word(),
            short_command(&t.command),
            id = t.id
        )
    };
    tasks.iter().filter(left).map(line).collect()
}

pub fn cancel(id: u64) -> Result<i32> {
    let client = Client::new();
    let so_far = RefCell::new(Stopping::default());
    let lock = daemon::lock()?;
    // Under the same lock as the end of the job, so that it cannot begin another wait in between.
    let waited_for = deadlock::waited_for(id, &lock);
    let ensure = || daemon::ensure(&client, &lock);
    let stopped = retry(ensure, || stop(&client, id, &mut so_far.borrow_mut()));
    if let (Err(e), Some(t)) = (&stopped, &so_far.borrow().stashed) {
        // Not cancelled, so it goes on waiting for its turn. Without this it would do so a little later.
        if e.code != Error::DAEMON && client.enqueue(t).is_ok() {
            let _ = client.save();
        }
    }
    stopped?;
    waited::forget(id);
    project::forget(id);
    // Collecting takes it again.
    drop(lock);
    let mut so_far = so_far.into_inner();
    // Collects a task that was running. For one that was queued this finds the saved result.
    let fin = match wait_for(&client, id, &mut so_far.created, None, false) {
        // What else is known is said all the same.
        Ok(Finished {
            unsaved: Some(line),
            ..
        }) => {
            if let Ok(tasks) = ask(&client, || client.status()) {
                let _ = out::stdout(left_lines(&tasks, &waited_for));
            }
            return Err(Error::fail(line));
        }
        Err(e) if e.code != Error::DAEMON => {
            let Ok(tasks) = ask(&client, || client.status()) else {
                return Err(e);
            };
            let ended = tasks.iter().any(|t| t.id == id && t.state.is_done());
            let _ = out::stdout(left_lines(&tasks, &waited_for));
            return Err(match ended {
                true => Error::fail(format!(
                    "qrun: task {id} has ended, but cannot be collected: {}",
                    reason(&e)
                )),
                false => e,
            });
        }
        fin => fin?,
    };
    // A job can end by itself just before it is killed. Then it has an exit code of its own.
    let own_code = matches!(fin.word.as_str(), "ok" | "failed");
    let cancelled = fin.word == CANCELLED.0 || so_far.killed && !own_code;
    out::stdout(if cancelled {
        format!("qrun: cancelled task {id}\n")
    } else {
        format!(
            "qrun: task {id} had already ended, {} (exit {})\n",
            fin.word, fin.exit
        )
    })?;
    if !waited_for.is_empty() {
        match ask(&client, || client.status()) {
            Ok(tasks) => {
                out::stdout(left_lines(&tasks, &waited_for))?;
            }
            // The task is cancelled all the same.
            Err(e) => {
                let ids: Vec<String> = waited_for.iter().map(u64::to_string).collect();
                out::error(&Error::fail(format!(
                    "qrun: task {}, which task {id} waited for, may go on: {}",
                    ids.join(" and task "),
                    reason(&e)
                )));
            }
        }
    }
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_directory_gives_way_before_the_project() {
        assert_eq!(shares(7, 28, 60), (7, 28), "room for both");
        assert_eq!(shares(7, 28, 23), (7, 16));
        assert_eq!(shares(20, 28, 23), (13, 10));
        assert_eq!(shares(20, 28, 8), (10, 10), "the least");
        assert_eq!(shares(7, 5, 0), (7, 5), "less than that");
    }

    #[test]
    fn an_error_that_ends_a_wait_says_once_what_is_known_of_the_job() {
        let said = |reason: &str, ended| {
            let e = not_lost(Error::daemon(reason), 12, ended);
            assert_eq!(e.code, Error::DAEMON);
            assert_eq!(e.msg.lines().count(), 1);
            let (_, said) = e.msg.rsplit_once("; ").unwrap();
            (said.to_string(), e.msg.matches("qrun wait").count())
        };
        let rest = "so do not run its command again";
        let result = "qrun wait 12 prints its result";
        let may = format!("task 12 may still run or have ended, {rest}");
        assert_eq!(said("frozen", false), (format!("{may}: {result}"), 1));
        let ended = format!("task 12 has ended, {rest}: {result}");
        assert_eq!(said("frozen", true), (ended, 1));
        // This one names `qrun wait` itself.
        let full = io::Error::from_raw_os_error(libc::ENOSPC).to_string();
        assert_eq!(said(&full, false), (may, 1));
    }

    /// A log that can be read `reads` times from its start, and once more only in part.
    struct Failing {
        log: io::Cursor<&'static [u8]>,
        reads: usize,
    }

    impl Read for Failing {
        fn read(&mut self, to: &mut [u8]) -> io::Result<usize> {
            if self.reads == 0 && self.log.position() > 0 {
                return Err(io::Error::other("the disk is gone"));
            }
            let n = if self.reads == 0 { 4 } else { to.len() };
            self.log.read(&mut to[..n])
        }
    }

    impl Seek for Failing {
        fn seek(&mut self, to: io::SeekFrom) -> io::Result<u64> {
            self.reads = self.reads.saturating_sub(1);
            self.log.seek(to)
        }
    }

    #[test]
    fn a_read_error_after_the_first_lines_leaves_the_result_line_and_the_exit_code() {
        let now = Utc::now();
        let fin = Finished {
            id: 5,
            created_at: now,
            command: "false".into(),
            word: "failed".into(),
            exit: 7,
            waited: 0.0,
            ran: 0.0,
            reason: None,
            log: Some("LOG".into()),
            unsaved: None,
        };
        // It is read to count the lines, to measure them and to print them.
        let open = |_: &Path| {
            let log = io::Cursor::new(&b"a\nb\nc\n"[..]);
            Ok(Failing { log, reads: 3 })
        };
        let printed = RefCell::new(String::new());
        let print = |text: &str| {
            *printed.borrow_mut() += text;
            Ok(true)
        };
        let error = |e: &Error| *printed.borrow_mut() += &format!("stderr: {}\n", e.msg);
        let exit = report_to(String::new(), &fin, None, open, print, error);
        assert_eq!(exit, 7);
        let printed = printed.into_inner();
        let (before, result) = printed.trim_end().rsplit_once('\n').unwrap();
        let reason = "stderr: qrun: cannot read LOG: the disk is gone";
        assert_eq!(before, format!("qrun: 3 lines\na\nb\n{reason}"));
        assert!(
            result.contains("qrun: task 5 failed (exit 7), "),
            "{result}"
        );
    }

    #[test]
    fn a_missing_shell_is_not_a_missing_directory() {
        let why = "No such file or directory";
        let there = std::env::temp_dir().display().to_string();
        assert_eq!(
            cannot_start("/no\nne", why, false),
            format!("cannot start in /no, ne: {why}")
        );
        assert_eq!(
            cannot_start(&there, "Argument list too long", true),
            format!("cannot start in {there}: Argument list too long")
        );
        assert_eq!(
            cannot_start(&there, why, true),
            format!("cannot start in {there}: {why}")
        );
        assert_eq!(
            cannot_start(&there, why, false),
            format!(
                "cannot start /bin/sh in {there}: {why}; install a shell there, qrun starts every job with it"
            )
        );
    }

    /// The reason is one that an older qrun has saved.
    #[test]
    fn a_report_shows_no_code_of_a_path() {
        let now = Utc::now();
        let mut fin = Finished {
            id: 5,
            created_at: now,
            command: "true".into(),
            word: "ok".into(),
            exit: 0,
            waited: 0.0,
            ran: 0.0,
            reason: None,
            log: Some("/a\u{1b}[2J\u{9b}H/5.log".into()),
            unsaved: None,
        };
        let report = |fin: &Finished| {
            let printed = RefCell::new(String::new());
            let print = |text: &str| {
                *printed.borrow_mut() += text;
                Ok(true)
            };
            let open = |_: &Path| Ok(io::Cursor::new(&b""[..]));
            report_to(String::new(), fin, None, open, print, |_| ());
            printed.into_inner()
        };
        let text = report(&fin);
        assert!(text.contains(", log /a [2J H/5.log"), "{text:?}");
        fin.log = None;
        fin.reason = Some("cannot start in /a\u{1b}[2J\u{7f}: gone".into());
        let text = report(&fin);
        assert!(
            text.starts_with("qrun: task 5 cannot start in /a [2J : gone\n"),
            "{text:?}"
        );
    }

    #[test]
    fn only_a_name_that_qrun_gives_is_a_saved_file() {
        for kind in ["log", "json", "part"] {
            let name = format!("20261218-211500.482913Z-12.{kind}");
            assert_eq!(saved_id(&name), Some(12), "{name}");
        }
        let given = log_name("2026-12-18T21:15:00Z".parse().unwrap(), 0);
        assert_eq!(saved_id(&given), Some(0));
        for name in [
            "notes.txt",
            "server-2026-01.log",
            "fooZ-7.log",
            "20261218-211500-12.log",
            "20261218-211500Z-12.log",
            "20261218-211500.482Z-12.log",
            "20261218-211500.4829130Z-12.log",
            "20261318-211500.482913Z-12.log",
            "20261218-251500.482913Z-12.log",
            "2026128-211500.482913Z-12.log",
            "20261218-211500.482913Z-012.log",
            "20261218-211500.482913Z-+12.log",
            "20261218-211500.482913Z-12",
            "20261218-211500.482913Z-12.txt",
            "20261218-211500.482913Z-12.log.gz",
            "20261218-211500.482913Z-12 2.log",
            "20261218-211500.482913Z-.log",
            " 20261218-211500.482913Z-12.log",
            "my-20261218-211500.482913Z-12.log",
        ] {
            assert_eq!(saved_id(name), None, "{name}");
        }
    }

    #[test]
    fn names_of_saved_results_ignore_the_time_zone_and_sort_by_creation() {
        let name = |at: &str| log_name(at.parse().unwrap(), 7);
        // The clocks in Berlin go back between these two.
        let earlier = name("2026-10-25T02:30:00+02:00");
        assert_eq!(earlier, "20261025-003000.000000Z-7.log");
        let later = name("2026-10-25T02:10:00.000001+01:00");
        assert_eq!(later, "20261025-011000.000001Z-7.log");
        assert!(earlier < later);
    }

    #[test]
    fn a_sign_of_life_is_due_after_every_four_minutes() {
        let mut sign = SignOfLife::new(SILENCE);
        let began = sign.last;
        let due = |sign: &SignOfLife, secs| sign.due(began + Duration::from_secs(secs));
        assert!(!due(&sign, 0));
        assert!(!due(&sign, 239));
        assert!(due(&sign, 240));
        assert!(due(&sign, 300), "it was not written yet");
        sign.last = began + Duration::from_secs(241);
        assert!(!due(&sign, 480));
        assert!(due(&sign, 481));
    }

    #[test]
    fn a_sign_of_life_names_the_state_and_the_place_or_the_time() {
        let at = "2026-12-24T12:00:00Z";
        let task = |id: usize, status: Value| {
            json!({"id": id, "created_at": at, "original_command": "true", "command": "true",
                   "path": "/tmp", "envs": {}, "group": "gpu", "dependencies": [], "priority": 0,
                   "label": format!("{} qrun-1-1", id + 10), "status": status})
        };
        let queued = json!({"Queued": {"enqueued_at": at}});
        let running = json!({"Running": {"enqueued_at": at, "start": at}});
        let lines = |limit: usize| {
            let state: pueue_lib::State = serde_json::from_value(json!({
                "tasks": {"0": task(0, running.clone()), "1": task(1, queued.clone()),
                          "2": task(2, queued.clone())},
                "groups": {"gpu": {"status": "Running", "parallel_tasks": limit}}
            }))
            .unwrap();
            let now = Snapshot::from(state);
            let later = "2026-12-24T12:04:10Z".parse().unwrap();
            let lines = now.tasks.iter().map(|t| still(t, &now, later));
            lines.collect::<String>()
        };
        assert_eq!(
            lines(1),
            "qrun: task 10 still running, 4m10s\nqrun: task 11 still queued, 1 ahead\n\
             qrun: task 12 still queued, 2 ahead\n"
        );
        assert!(lines(2).contains("\nqrun: task 11 still queued\n"));
    }

    #[test]
    fn only_a_task_that_ended_more_than_a_week_ago_is_old() {
        let old = |status: Value| {
            let task: pueue_lib::Task = serde_json::from_value(json!({
                "id": 1, "created_at": "2026-01-01T00:00:00Z", "original_command": "true",
                "command": "true", "path": "/tmp", "envs": {}, "group": "gpu",
                "dependencies": [], "priority": 0, "label": null, "status": status
            }))
            .unwrap();
            is_old(&task.into(), "2026-12-24T12:00:00Z".parse().unwrap())
        };
        let (enqueued, start) = ("2026-01-01T00:00:00Z", "2026-01-01T00:00:01Z");
        let done = |end: &str| {
            json!({"Done": {"enqueued_at": enqueued, "start": start, "end": end,
                            "result": "Success"}})
        };
        assert!(old(done("2026-12-17T11:59:59Z")));
        assert!(!old(done("2026-12-17T12:00:01Z")));
        assert!(!old(json!({"Queued": {"enqueued_at": enqueued}})));
        assert!(!old(json!({"Stashed": {"enqueue_at": null}})));
        for word in ["Running", "Paused"] {
            assert!(!old(
                json!({word: {"enqueued_at": enqueued, "start": start}})
            ));
        }
    }
}
