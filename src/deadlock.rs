//! Jobs that would wait for each other for ever (docs/features/run.md, "Two jobs that wait for each
//! other"). Every `run` and `wait` inside a job writes down which job waits for which task, and is
//! refused if, for all that is known here, no job of the circle that it closes could end.
use crate::config;
use crate::daemon::{self, Lock};
use crate::pueue::{Snapshot, State};
use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File, OpenOptions, TryLockError};
use std::path::{Path, PathBuf};

/// What a command is going to wait for.
pub enum Target<'a> {
    Task(u64),
    /// A new task in this group.
    New(&'a str),
}

/// The job, `job` itself or another, whose end `target` needs and that can only end after `job`. A wait
/// in the background of a job and one with a time limit count like any other, though the job may end
/// without them.
pub fn in_the_way(job: u64, target: Target, now: &Snapshot, lock: &Lock) -> Option<u64> {
    let open: Vec<Open> = (now.tasks.iter())
        .filter(|t| !t.state.is_done())
        .map(|t| Open {
            id: t.id,
            group: &t.group,
            runs: matches!(t.state, State::Running | State::Paused),
        })
        .collect();
    let queue = Queue {
        open,
        limits: &now.groups,
        waits: going_on(&config::waits(), lock),
    };
    queue.in_the_way(job, target)
}

/// A wait that goes on. Its file is named `JOB-TASK-PID` and locked by the process that waits. The
/// system ends the lock with the process, however that ends, so a file without one means nothing.
pub struct Wait {
    path: PathBuf,
    _file: File,
}

impl Wait {
    /// `None` if it cannot be written down. Then nobody is refused because of it.
    pub fn begin(job: u64, task: u64, _lock: &Lock) -> Option<Wait> {
        Wait::begin_in(&config::waits(), job, task)
    }

    fn begin_in(dir: &Path, job: u64, task: u64) -> Option<Wait> {
        // As in `waited::expect`.
        let _ = fs::create_dir(dir);
        let path = dir.join(format!("{job}-{task}-{}", std::process::id()));
        let mut options = OpenOptions::new();
        let file = options.create(true).append(true).open(&path).ok()?;
        file.try_lock().ok()?;
        Some(Wait { path, _file: file })
    }
}

impl Drop for Wait {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

/// The tasks that this job waits for. Asked before the job is killed, because its waits end with it.
pub fn waited_for(job: u64, lock: &Lock) -> BTreeSet<u64> {
    let waits = going_on(&config::waits(), lock).into_iter();
    waits.filter(|w| w.0 == job).map(|w| w.1).collect()
}

/// Which job waits for which task. Removes what killed processes have left. The lock keeps a file from
/// being looked at before its owner has locked it.
fn going_on(dir: &Path, _lock: &Lock) -> Vec<(u64, u64)> {
    let files = fs::read_dir(dir).into_iter().flatten().flatten();
    files.filter_map(|f| wait_of(&f.path())).collect()
}

fn wait_of(path: &Path) -> Option<(u64, u64)> {
    let name = path.file_name()?.to_str()?;
    let numbers: Vec<u64> = name.split('-').map_while(|n| n.parse().ok()).collect();
    let [job, task, pid] = numbers[..] else {
        return None;
    };
    // Not a date, or whatever else somebody has put here.
    if format!("{job}-{task}-{pid}") != name {
        return None;
    }
    match File::open(path).ok()?.try_lock() {
        Err(TryLockError::WouldBlock) => Some((job, task)),
        Ok(()) => {
            if fs::symlink_metadata(path).is_ok_and(|m| daemon::is_own_file(&m)) {
                let _ = fs::remove_file(path);
            }
            None
        }
        Err(TryLockError::Error(_)) => None,
    }
}

/// An unfinished task. If it does not run, it is still queued.
struct Open<'a> {
    id: u64,
    group: &'a str,
    runs: bool,
}

struct Queue<'a> {
    open: Vec<Open<'a>>,
    limits: &'a BTreeMap<String, usize>,
    /// Which job waits for which task. A task that is not open has ended.
    waits: Vec<(u64, u64)>,
}

impl Queue<'_> {
    /// The running jobs that keep a task of this group from ever starting, if only `ending` end.
    /// Empty if enough places get free.
    fn blockers(&self, group: &str, ending: &BTreeSet<u64>) -> Vec<u64> {
        let limit = self.limits.get(group).copied().unwrap_or(1);
        let mut stuck: Vec<u64> = (self.open.iter())
            .filter(|t| t.runs && t.group == group && !ending.contains(&t.id))
            .map(|t| t.id)
            .collect();
        if stuck.len() < limit {
            stuck.clear();
        }
        stuck
    }

    /// The open tasks that end sooner or later, if `never` does not. A running job ends if all that it
    /// waits for does, and a queued one if it gets a place: what it will do then is not known.
    fn ending(&self, never: Option<u64>) -> BTreeSet<u64> {
        let mut ending = BTreeSet::new();
        loop {
            let ends = |id: u64| ending.contains(&id) || self.open.iter().all(|t| t.id != id);
            let more: Vec<u64> = (self.open.iter())
                .filter(|t| !ending.contains(&t.id) && Some(t.id) != never)
                .filter(|t| match t.runs {
                    true => self.waits.iter().all(|w| w.0 != t.id || ends(w.1)),
                    false => self.blockers(t.group, &ending).is_empty(),
                })
                .map(|t| t.id)
                .collect();
            if more.is_empty() {
                return ending;
            }
            ending.extend(more);
        }
    }

    /// A job that `target` has to wait for and that itself can only end after `job`. One that stands
    /// still for another reason is no ground to refuse `job`.
    fn in_the_way(&self, job: u64, target: Target) -> Option<u64> {
        let ending = self.ending(Some(job));
        let task = |id: u64| self.open.iter().find(|t| t.id == id);
        let blockers = match target {
            Target::New(group) => self.blockers(group, &ending),
            Target::Task(id) => match task(id) {
                Some(t) if !t.runs => self.blockers(t.group, &ending),
                Some(_) if !ending.contains(&id) => vec![id],
                _ => vec![],
            },
        };
        let without = self.ending(None);
        blockers.into_iter().find(|id| without.contains(id))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The running jobs, the queued ones and the waits. Group `two` has a limit of 2, the others of 1.
    fn in_the_way(
        runs: &[(u64, &str)],
        queued: &[(u64, &str)],
        waits: &[(u64, u64)],
        job: u64,
        target: Target,
    ) -> Option<u64> {
        let open = |runs| move |&(id, group)| Open { id, group, runs };
        let limits = BTreeMap::from([("two".to_string(), 2)]);
        let queue = Queue {
            open: (runs.iter().map(open(true)))
                .chain(queued.iter().map(open(false)))
                .collect(),
            limits: &limits,
            waits: waits.to_vec(),
        };
        queue.in_the_way(job, target)
    }

    #[test]
    fn a_circle_of_jobs_is_found() {
        let two = [(1, "a"), (2, "b")];
        let new = |waits: &[_], queued: &[_]| in_the_way(&two, queued, waits, 2, Target::New("a"));
        assert_eq!(new(&[(1, 3)], &[(3, "b")]), Some(1));
        // The first job does not wait, or for a task that has ended.
        assert_eq!(new(&[], &[(3, "b")]), None);
        assert_eq!(new(&[(1, 3)], &[]), None);

        // An existing task: a running one, and one that is queued behind the first job.
        let task = |id| in_the_way(&two, &[(3, "b"), (4, "a")], &[(1, 3)], 2, Target::Task(id));
        assert_eq!(task(1), Some(1));
        assert_eq!(task(4), Some(1));
        assert_eq!(task(9), None);

        // Through a third job, and through a job that the first one runs.
        let three = [(1, "a"), (2, "b"), (3, "c")];
        let queued = [(4, "b"), (5, "c")];
        let waits = [(1, 4), (2, 5)];
        let found = in_the_way(&three, &queued, &waits, 3, Target::New("a"));
        assert_eq!(found, Some(1));
        let waits = [(1, 2), (2, 5)];
        let found = in_the_way(&three, &queued, &waits, 3, Target::New("a"));
        assert_eq!(found, Some(1));
    }

    #[test]
    fn a_place_that_gets_free_is_no_circle() {
        let queued = [(9, "b")];
        let new = |runs: &[_], waits: &[_]| in_the_way(runs, &queued, waits, 2, Target::New("two"));
        // One place is free, or another job will leave one.
        assert_eq!(new(&[(1, "two"), (2, "b")], &[(1, 9)]), None);
        let runs = [(1, "two"), (2, "b"), (3, "two")];
        assert_eq!(new(&runs, &[(1, 9)]), None);
        // Both places are held by jobs that wait for this one.
        assert_eq!(new(&runs, &[(1, 9), (3, 9)]), Some(1));
    }

    #[test]
    fn a_job_outside_the_circle_is_not_refused() {
        // Jobs 1 and 2 already wait for each other, as they can when one of them runs an older qrun.
        // Job 3 stands still too, but goes on once somebody cancels one of the two.
        let runs = [(1, "a"), (2, "b"), (3, "c")];
        let waits = [(1, 2), (2, 1)];
        assert_eq!(in_the_way(&runs, &[], &waits, 3, Target::New("a")), None);
        assert_eq!(in_the_way(&runs, &[], &waits, 3, Target::Task(1)), None);
    }

    #[test]
    fn a_wait_counts_only_while_its_process_holds_it() {
        let dir = std::env::temp_dir().join(format!("qrun-unit-waits-{}", std::process::id()));
        let wait = Wait::begin_in(&dir, 1, 2).unwrap();
        // Left by a process that was killed.
        let left = dir.join("3-4-5");
        fs::write(&left, "").unwrap();
        assert_eq!(wait_of(&wait.path), Some((1, 2)));
        assert_eq!(wait_of(&left), None);
        assert!(!left.exists());
        for name in ["2026-12-notes.md", "3-4", "3-4-5-6", "2026-12-05"] {
            let other = dir.join(name);
            fs::write(&other, "").unwrap();
            assert_eq!(wait_of(&other), None);
            assert!(other.exists(), "{name}");
        }
        let path = wait.path.clone();
        drop(wait);
        assert!(!path.exists());
        let _ = fs::remove_dir_all(&dir);
    }
}
