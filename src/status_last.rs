//! What `status` showed last, kept in a file, so that a repeated check can be answered with one line
//! (docs/features/status.md, "A repeated check").
use crate::config;
use crate::daemon;
use crate::pueue::{State, Task};
use chrono::{DateTime, TimeDelta, Utc};
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};

const WINDOW: TimeDelta = TimeDelta::minutes(5);

pub fn path() -> PathBuf {
    config::cache_dir().join("status-last")
}

#[derive(Debug, Clone, PartialEq)]
pub struct Shown {
    at: DateTime<Utc>,
    /// Id, creation time and state of each task, sorted by id.
    tasks: Vec<(u64, String, String)>,
}

impl Shown {
    pub fn new(tasks: &[Task], at: DateTime<Utc>) -> Shown {
        let tasks = tasks
            .iter()
            .map(|t| (t.id, t.created_at.to_rfc3339(), t.state.word().to_string()))
            .collect();
        Shown { at, tasks }
    }

    /// `None` if the file is missing or cannot be understood.
    pub fn load(path: &Path) -> Option<Shown> {
        let v: Value = serde_json::from_str(&fs::read_to_string(path).ok()?).ok()?;
        let task = |t: &Value| {
            Some((
                t["id"].as_u64()?,
                t["created_at"].as_str()?.to_string(),
                t["state"].as_str()?.to_string(),
            ))
        };
        Some(Shown {
            at: v["shown_at"].as_str()?.parse().ok()?,
            tasks: v["tasks"]
                .as_array()?
                .iter()
                .map(task)
                .collect::<Option<_>>()?,
        })
    }

    /// A file that cannot be written only means that the next call prints the table.
    pub fn save(&self, path: &Path) {
        let tasks: Vec<Value> = self
            .tasks
            .iter()
            .map(|(id, created, state)| json!({"id": id, "created_at": created, "state": state}))
            .collect();
        let v = json!({"shown_at": self.at.to_rfc3339(), "tasks": tasks});
        if let Some(dir) = path.parent() {
            let _ = daemon::create_private_dir(dir);
        }
        let _ = fs::write(path, format!("{v}\n"));
    }

    /// If `self` only repeats `previous`: how many seconds ago that was shown. `None` means that the
    /// table is to be printed.
    pub fn repeats(&self, previous: Option<&Shown>, terminal: bool) -> Option<f64> {
        let previous = previous.filter(|p| !terminal && p.tasks == self.tasks)?;
        let ago = self.at - previous.at;
        (ago >= TimeDelta::zero() && ago < WINDOW).then(|| ago.as_seconds_f64())
    }

    /// How busy the queue is, such as `1 running, 2 queued`: a count for each state that occurs.
    pub fn counts(&self) -> String {
        let counts: Vec<String> = [State::Running, State::Queued, State::Paused, State::Stashed]
            .iter()
            .map(|s| (self.tasks.iter().filter(|t| t.2 == s.word()).count(), s))
            .filter(|(n, _)| *n > 0)
            .map(|(n, s)| format!("{n} {}", s.word()))
            .collect();
        if counts.is_empty() {
            return "queue empty".into();
        }
        counts.join(", ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::MetadataExt;

    fn shown(at: &str, tasks: &[(u64, &str, &str)]) -> Shown {
        Shown {
            at: at.parse().unwrap(),
            tasks: tasks
                .iter()
                .map(|(id, created, state)| (*id, created.to_string(), state.to_string()))
                .collect(),
        }
    }

    const NOON: &str = "2026-12-24T12:00:00Z";

    #[test]
    fn a_terminal_always_gets_the_table() {
        let previous = shown(NOON, &[(1, "a", "running")]);
        let now = shown("2026-12-24T12:00:20Z", &[(1, "a", "running")]);
        assert_eq!(now.repeats(Some(&previous), false), Some(20.0));
        assert_eq!(now.repeats(Some(&previous), true), None);
        assert_eq!(now.repeats(None, false), None);
    }

    #[test]
    fn a_cache_folder_that_is_missing_is_made_for_this_user_only() {
        let base = std::env::temp_dir().join(format!("qrun-unit-last-{}", std::process::id()));
        let path = base.join(".cache/qrun/status-last");
        shown(NOON, &[]).save(&path);
        let mode = fs::metadata(path.parent().unwrap()).map(|m| m.mode() & 0o777);
        let loaded = Shown::load(&path).is_some();
        let _ = fs::remove_dir_all(&base);
        assert_eq!(mode.unwrap(), 0o700);
        assert!(loaded);
    }

    #[test]
    fn only_the_last_five_minutes_count() {
        let previous = shown(NOON, &[]);
        let ago = |at: &str| shown(at, &[]).repeats(Some(&previous), false);
        assert_eq!(ago(NOON), Some(0.0));
        assert_eq!(ago("2026-12-24T12:04:59Z"), Some(299.0));
        assert_eq!(ago("2026-12-24T12:05:00Z"), None);
        assert_eq!(ago("2026-12-24T11:59:59Z"), None, "shown in the future");
    }

    #[test]
    fn any_difference_in_the_tasks_counts() {
        let previous = shown(NOON, &[(1, "a", "running"), (2, "b", "queued")]);
        let same = |tasks| shown(NOON, tasks).repeats(Some(&previous), false).is_some();
        assert!(same(&[(1, "a", "running"), (2, "b", "queued")]));
        assert!(!same(&[(1, "a", "running"), (2, "b", "running")]), "state");
        assert!(
            !same(&[(1, "a", "running"), (2, "c", "queued")]),
            "another task"
        );
        assert!(!same(&[(1, "a", "running")]), "one less");
        assert!(!same(&[]), "none left");
    }

    #[test]
    fn only_states_that_occur_are_counted_and_running_comes_first() {
        let counts = |states: &[&str]| {
            let tasks: Vec<_> = (0..).zip(states).map(|(id, s)| (id, "a", *s)).collect();
            shown(NOON, &tasks).counts()
        };
        assert_eq!(counts(&[]), "queue empty");
        assert_eq!(counts(&["queued"]), "1 queued");
        assert_eq!(
            counts(&["queued", "running", "queued"]),
            "1 running, 2 queued"
        );
        assert_eq!(
            counts(&["stashed", "paused", "queued", "running", "paused"]),
            "1 running, 1 queued, 2 paused, 1 stashed"
        );
    }
}
