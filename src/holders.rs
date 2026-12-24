//! The jobs whose places a command may not wait for: the job it runs in, and those that job was queued
//! from. Every job carries them in its environment (docs/features/run.md, "Inside a job").
use crate::config;
use crate::pueue::{self, Error, State, Task};

/// Holds a JSON list of `[directory of the daemon, label of the task]`, the job itself last. It names
/// jobs of every daemon on the way, because a job of another `QRUN_HOME` can call this one again.
pub const VARIABLE: &str = "QRUN_HOLDERS";

/// A label is never given twice, not even after the daemon's directory was deleted.
type Holder = (String, String);

#[derive(Debug, Default)]
pub struct Holders(Vec<Holder>);

/// The daemon's directory, the same for every path that leads to it.
fn daemon() -> String {
    let dir = config::daemon_dir();
    let dir = dir.canonicalize().unwrap_or(dir);
    dir.to_string_lossy().into_owned()
}

fn unfinished<'a>(label: &str, tasks: &'a [Task]) -> Option<&'a Task> {
    tasks
        .iter()
        .find(|t| t.label.as_deref() == Some(label) && !t.state.is_done())
}

impl Holders {
    /// Those of this process. None outside a job, and none if the variable is not one of qrun's.
    pub fn of_this_process() -> Holders {
        let text = std::env::var(VARIABLE).unwrap_or_default();
        Holders(serde_json::from_str(&text).unwrap_or_default())
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The id of the job that this process runs in, if that is one of this `QRUN_HOME`.
    pub fn job(&self) -> Option<u64> {
        let (dir, label) = self.0.last()?;
        (*dir == daemon()).then(|| pueue::number(label))?
    }

    /// The unfinished ones among `tasks`, which are those of this `QRUN_HOME`. The nearest is first.
    fn holding<'a>(&self, tasks: &'a [Task]) -> Vec<&'a Task> {
        let here = daemon();
        let labels = self.0.iter().rev().filter(|(d, _)| *d == here);
        labels.filter_map(|(_, l)| unfinished(l, tasks)).collect()
    }

    /// An error if a new task in `group` would have to wait for one of these.
    pub fn check_group(&self, group: &str, tasks: &[Task]) -> Result<(), Error> {
        let holding = self.holding(tasks);
        match holding.iter().find(|t| t.group == group) {
            Some(t) => Err(refusal(t)),
            None => Ok(()),
        }
    }

    /// An error if the end of task `id` has to wait for one of these.
    pub fn check_task(&self, id: u64, tasks: &[Task]) -> Result<(), Error> {
        if let Some(t) = self.holding(tasks).iter().find(|t| t.id == id) {
            return Err(refusal(t));
        }
        match tasks.iter().find(|t| t.id == id) {
            Some(t) if matches!(t.state, State::Queued | State::Stashed) => {
                self.check_group(&t.group, tasks)
            }
            _ => Ok(()),
        }
    }

    /// The variable for a new task with this label. Those that have ended are left out, so that it
    /// does not grow for ever in a job that queues its own successor.
    pub fn for_task(&self, label: &str, tasks: &[Task]) -> String {
        let here = daemon();
        let mut all = self.0.clone();
        all.retain(|(d, l)| *d != here || unfinished(l, tasks).is_some());
        all.push((here, label.to_string()));
        serde_json::json!(all).to_string()
    }
}

fn refusal(t: &Task) -> Error {
    Error::fail(format!(
        "qrun: task {} already holds a place in group {} and would wait for itself; \
         run this command without qrun",
        t.id, t.group
    ))
}
