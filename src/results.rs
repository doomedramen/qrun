//! The results of jobs that the daemon could not save in its queue. pueue then ends the daemon, and the
//! queue file goes on calling these jobs running. So the daemon notes them beside the records of its
//! jobs (`jobs`), and the next daemon puts them into the queue
//! ([decision](../docs/decisions/2026-12-24-results-the-queue-file-lacks.md)).
//!
//! A note is an empty file, `result.TASK.EXIT.TIME`: pueue's id of the task, the exit code or `killed`,
//! and the end in nanoseconds since 1970.
use crate::jobs;
use pueue_lib::TaskResult;
use std::collections::BTreeMap;
use std::fmt::Debug;
use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, SystemTime};
use tracing::field::{Field, Visit};
use tracing::level_filters::LevelFilter;
use tracing::{Event, Level, Subscriber};
use tracing_subscriber::fmt::time::ChronoLocal;
use tracing_subscriber::layer::{Context, SubscriberExt};
use tracing_subscriber::util::{SubscriberInitExt, TryInitError};
use tracing_subscriber::Layer;

const KILLED: &str = "killed";
/// A file that is deleted before the notes are written. On a full disk nothing can be created, not even an
/// empty file, but something can be deleted, and the room is free at once (seen on APFS and HFS+).
const RESERVE: &str = "reserve";
const RESERVE_SIZE: usize = 64 * 1024;

#[derive(Clone, Debug, PartialEq)]
pub struct Ended {
    pub result: TaskResult,
    pub time: SystemTime,
}

impl Ended {
    fn note(&self, task: usize) -> Option<String> {
        let exit = match &self.result {
            TaskResult::Success => "0".to_string(),
            TaskResult::Failed(code) => code.to_string(),
            TaskResult::Killed => KILLED.to_string(),
            _ => return None,
        };
        let time = self.time.duration_since(SystemTime::UNIX_EPOCH).ok()?;
        Some(format!("result.{task}.{exit}.{}", time.as_nanos()))
    }

    fn from_note(name: &str) -> Option<(usize, Ended)> {
        let mut parts = name.strip_prefix("result.")?.split('.');
        let task = parts.next()?.parse().ok()?;
        let result = match parts.next()? {
            KILLED => TaskResult::Killed,
            "0" => TaskResult::Success,
            code => TaskResult::Failed(code.parse().ok()?),
        };
        let time = Duration::from_nanos(parts.next()?.parse().ok()?);
        let time = SystemTime::UNIX_EPOCH + time;
        Some((task, Ended { result, time }))
    }
}

/// The newest noted result of each task.
pub fn noted(dir: &Path) -> io::Result<BTreeMap<usize, Ended>> {
    let mut all: BTreeMap<usize, Ended> = BTreeMap::new();
    for entry in fs::read_dir(dir)? {
        let name = entry?.file_name();
        let Some((task, ended)) = name.to_str().and_then(Ended::from_note) else {
            continue;
        };
        if all.get(&task).is_none_or(|e| e.time < ended.time) {
            all.insert(task, ended);
        }
    }
    Ok(all)
}

/// The end of a job in the words of pueue's log. pueue is pinned to an exact version, and has no other
/// place that tells this before it saves the queue. If the words change, tests fail, and results that
/// could not be saved are unknown, not wrong.
fn ended(message: &str) -> Option<(usize, TaskResult)> {
    let (task, result) = message
        .strip_prefix("Task ")?
        .split_once(" finished with result: ")?;
    let result = match result {
        "Success" => TaskResult::Success,
        "Killed" => TaskResult::Killed,
        code => {
            let code = code.strip_prefix("Failed(")?.strip_suffix(')')?;
            TaskResult::Failed(code.parse().ok()?)
        }
    };
    Some((task.parse().ok()?, result))
}

/// What pueue logs right before it kills all jobs, because the daemon is to end: on SIGTERM, and when the
/// queue cannot be saved. If the words change, tests fail.
const KILLS_ALL: &str = "Killing all running tasks";

#[derive(Default)]
struct Message(String);

impl Visit for Message {
    fn record_debug(&mut self, field: &Field, value: &dyn Debug) {
        if field.name() == "message" {
            self.0 = format!("{value:?}");
        }
    }
}

/// Follows pueue's log in the thread that writes it, so nothing goes on meanwhile.
struct Keeper {
    /// Where the notes go.
    dir: PathBuf,
    state_file: PathBuf,
    /// The last result of each task, saved or not.
    ended: Mutex<BTreeMap<usize, Ended>>,
}

impl Keeper {
    fn hear(&self, level: Level, message: &str) {
        let Ok(mut all) = self.ended.lock() else {
            return;
        };
        if let Some((task, result)) = ended(message) {
            let time = SystemTime::now();
            all.insert(task, Ended { result, time });
        }
        // pueue logs an error when it cannot save the queue, and ends the daemon after that.
        if level == Level::ERROR {
            // What is older than the queue file is in it.
            let saved = fs::metadata(&self.state_file).and_then(|m| m.modified());
            let saved = saved.unwrap_or(SystemTime::UNIX_EPOCH);
            all.retain(|_, e| e.time >= saved);
            if !all.is_empty() {
                let _ = fs::remove_file(self.dir.join(RESERVE));
            }
            for note in all.iter().filter_map(|(task, e)| e.note(*task)) {
                // Without the note the result is unknown, and is reported so.
                let _ = File::create(self.dir.join(note));
            }
        }
    }
}

impl<S: Subscriber> Layer<S> for Keeper {
    fn on_event(&self, event: &Event<'_>, _: Context<'_, S>) {
        let mut message = Message::default();
        event.record(&mut message);
        self.hear(*event.metadata().level(), &message.0);
        if message.0 == KILLS_ALL {
            jobs::end_rest_of_all(&self.dir);
        }
    }
}

/// Write pueue's log to stderr, and note in `dir` the results that it cannot save.
pub fn follow_log(dir: &Path, state_file: &Path) -> Result<(), TryInitError> {
    let log = tracing_subscriber::fmt::layer()
        .with_timer(ChronoLocal::new("%H:%M:%S".into()))
        .with_writer(io::stderr)
        // It would report a failed write to the same stderr, and panic when that fails too.
        .log_internal_errors(false);
    // Without it the notes are lost only if the disk is full.
    let _ = fs::write(dir.join(RESERVE), vec![1; RESERVE_SIZE]);
    let keeper = Keeper {
        dir: dir.into(),
        state_file: state_file.into(),
        ended: Mutex::default(),
    };
    tracing_subscriber::registry()
        .with(keeper)
        .with(log)
        .with(LevelFilter::INFO)
        .try_init()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_result_is_read_from_the_log_of_pueue() {
        let is = |result: &str| ended(&format!("Task 12 finished with result: {result}"));
        assert_eq!(is("Success"), Some((12, TaskResult::Success)));
        assert_eq!(is("Failed(3)"), Some((12, TaskResult::Failed(3))));
        assert_eq!(is("Killed"), Some((12, TaskResult::Killed)));
        for other in ["Errored", "Failed(x)", ""] {
            assert_eq!(is(other), None, "{other}");
        }
        // A job's command is in the log too.
        let command = "Started task: echo Task 1 finished with result: Success";
        assert_eq!(ended(command), None);
    }

    #[test]
    fn only_results_that_are_not_saved_are_noted() {
        let name = format!("qrun-unit-notes-{}", std::process::id());
        let dir = std::env::temp_dir().join(name);
        fs::create_dir_all(&dir).unwrap();
        let state_file = dir.join("state.json");
        let saved_at = |time: SystemTime| {
            let file = File::create(&state_file).unwrap();
            file.set_modified(time).unwrap();
        };
        let keeper = Keeper {
            dir: dir.clone(),
            state_file: state_file.clone(),
            ended: Mutex::default(),
        };
        fs::write(dir.join(RESERVE), "room").unwrap();
        let minute = Duration::from_secs(60);
        let say = |text: &str| keeper.hear(Level::INFO, text);
        say("Task 0 finished with result: Success");
        saved_at(SystemTime::now() + minute);
        keeper.hear(Level::ERROR, "something else");
        let saved = noted(&dir).unwrap();
        let kept = dir.join(RESERVE).exists();

        saved_at(SystemTime::now() - minute);
        say("Task 1 finished with result: Failed(3)");
        say("Task 2 finished with result: Failed(4)");
        let before_the_error = noted(&dir).unwrap();
        keeper.hear(Level::ERROR, "cannot save");
        say("Task 2 finished with result: Killed");
        keeper.hear(Level::ERROR, "cannot save");
        let all = noted(&dir).unwrap();
        let given_back = !dir.join(RESERVE).exists();
        let _ = fs::remove_dir_all(&dir);

        assert!(kept && given_back);
        assert_eq!(saved, BTreeMap::new());
        assert_eq!(before_the_error, BTreeMap::new());
        let all: Vec<_> = all.into_iter().map(|(task, e)| (task, e.result)).collect();
        assert_eq!(all, [(1, TaskResult::Failed(3)), (2, TaskResult::Killed)]);
    }
}
