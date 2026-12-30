//! Which project a job belongs to (docs/features/status.md, "The project").
//!
//! It is looked up when `run` or `submit` queues the job, because they look at its directory anyway, and noted in a
//! file of the task, `projects/ID`. So `status` never looks at the directory of a job: that may be deleted since then,
//! or on a network drive that does not answer. Whatever goes wrong here leaves no file, and the job has no name.
use crate::config;
use crate::pueue::Task;
use crate::waited;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fs::{self, File};
use std::io::Read;
use std::os::unix::ffi::OsStringExt;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq)]
pub struct Project {
    pub name: String,
    /// The folder with the files that the job sees: that of the repository itself, or of a linked worktree.
    checkout: String,
    is_worktree: bool,
}

impl Project {
    /// The one that `dir`, a canonical path, is in. As git does, it looks into each folder above too, but not on
    /// another file system. A submodule belongs to the project that it is in.
    pub fn of(dir: &Path) -> Option<Project> {
        let device = |folder: &Path| Some(fs::metadata(folder).ok()?.dev());
        let own = device(dir)?;
        let mut submodule = None;
        for folder in dir.ancestors().take_while(|f| device(f) == Some(own)) {
            let git = folder.join(".git");
            match fs::metadata(&git) {
                Ok(m) if m.is_file() => {
                    let place = place_of(folder, &git)?;
                    let linked = Project::linked(folder, &place)?;
                    if linked.is_worktree || !is_of_submodule(&place) {
                        return Some(linked);
                    }
                    submodule.get_or_insert(linked);
                }
                Ok(_) if is_git_dir(&git) => return Some(Project::at(folder, name(folder), false)),
                _ => (),
            }
        }
        // With what it is in out of reach.
        submodule
    }

    fn at(checkout: &Path, name: String, is_worktree: bool) -> Project {
        Project {
            name,
            checkout: checkout.to_string_lossy().into_owned(),
            is_worktree,
        }
    }

    /// The one of a folder whose `.git` is a file that names this place.
    fn linked(folder: &Path, git: &Path) -> Option<Project> {
        let Some(common) = line(&git.join("commondir")) else {
            // A submodule, or a repository that keeps its `.git` elsewhere.
            return Some(Project::at(folder, name(folder), false));
        };
        let common = git.join(common).canonicalize().ok()?;
        let own = name(&common);
        let name = if own.starts_with('.') {
            // `.git`, or a bare repository that is hidden in the folder of the project.
            name(common.parent()?)
        } else {
            own.strip_suffix(".git").unwrap_or(&own).to_string()
        };
        Some(Project::at(folder, name, true))
    }

    /// To be called before the daemon gets a new task.
    pub fn note(&self, id: u64) {
        let v = json!({"name": self.name, "checkout": self.checkout, "worktree": self.is_worktree});
        // As in `waited::expect`.
        let _ = fs::create_dir(config::projects());
        let _ = fs::write(path(id), format!("{v}\n"));
    }

    fn noted(id: u64) -> Option<Project> {
        let v: Value = serde_json::from_str(&fs::read_to_string(path(id)).ok()?).ok()?;
        Some(Project {
            name: v["name"].as_str()?.to_string(),
            checkout: v["checkout"].as_str()?.to_string(),
            is_worktree: v["worktree"].as_bool()?,
        })
    }
}

fn name(folder: &Path) -> String {
    let name = folder.file_name().unwrap_or(folder.as_os_str());
    name.to_string_lossy().into_owned()
}

/// Git passes over a folder `.git` that is none of its own.
fn is_git_dir(git: &Path) -> bool {
    fs::symlink_metadata(git.join("HEAD")).is_ok()
}

/// Git keeps the files of a submodule in the folder `modules` of the repository around it.
fn is_of_submodule(git: &Path) -> bool {
    let mut above = git.ancestors().skip(1);
    above.any(|folder| folder.ends_with("modules") && folder.parent().is_some_and(is_git_dir))
}

/// The last parts of a path, so many of them.
fn end(path: &Path, parts: usize) -> PathBuf {
    let all = path.components().count();
    path.components().skip(all - parts).collect()
}

/// What the file `.git` in a folder names, if that is there.
fn place_of(folder: &Path, file: &Path) -> Option<PathBuf> {
    let text = line(file)?.into_vec();
    let place = OsString::from_vec(text.strip_prefix(b"gitdir: ")?.to_vec());
    Some(folder.join(place)).filter(|place| is_git_dir(place))
}

/// The text of a file that git writes with one path in it.
fn line(file: &Path) -> Option<OsString> {
    // Nothing else is opened: a pipe could block.
    if !fs::metadata(file).ok()?.is_file() {
        return None;
    }
    let mut text = Vec::new();
    let most = 2 * libc::PATH_MAX as u64;
    File::open(file)
        .ok()?
        .take(most)
        .read_to_end(&mut text)
        .ok()?;
    while text.pop_if(|c| matches!(c, b'\n' | b'\r')).is_some() {}
    Some(OsString::from_vec(text))
}

fn path(id: u64) -> PathBuf {
    config::projects().join(id.to_string())
}

pub fn forget(id: u64) {
    let _ = fs::remove_file(path(id));
}

/// As `waited::forget_all_but`.
pub fn forget_all_but(ids: &[u64]) {
    waited::delete_all_but(&config::projects(), ids);
}

/// The projects of the tasks that are shown. Each is read once, also by a watch that looks every second.
#[derive(Default)]
pub struct Projects(BTreeMap<u64, Project>);

impl Projects {
    pub fn read(&mut self, tasks: &[Task]) {
        self.0.retain(|id, _| tasks.iter().any(|t| t.id == *id));
        for t in tasks {
            if !self.0.contains_key(&t.id) {
                self.0.extend(Project::noted(t.id).map(|p| (t.id, p)));
            }
        }
    }

    /// The name of the project of a task with this directory, and where in the project that is: the folder of the
    /// worktree, or `.` for that of the repository, and the path below it.
    pub fn place(&self, id: u64, dir: &str) -> Option<(&str, String, String)> {
        let project = self.0.get(&id)?;
        let below = Path::new(dir).strip_prefix(&project.checkout).ok()?;
        let below = below.to_string_lossy().into_owned();
        Some((&project.name, self.folder(project), below))
    }

    /// With as many of the folders around it as it takes to tell a worktree from the others of its project.
    fn folder(&self, project: &Project) -> String {
        if !project.is_worktree {
            return ".".into();
        }
        let checkout = Path::new(&project.checkout);
        let is_other = |p: &&Project| {
            p.is_worktree && p.name == project.name && p.checkout != project.checkout
        };
        let others: Vec<&Project> = self.0.values().filter(is_other).collect();
        // Some tools give each worktree the name of the project, in a folder of its own.
        let least = 1 + usize::from(name(checkout) == project.name);
        let own = (least..checkout.components().count())
            .map(|parts| end(checkout, parts))
            .find(|end| !others.iter().any(|p| Path::new(&p.checkout).ends_with(end)));
        own.map_or(project.checkout.clone(), |end| {
            end.to_string_lossy().into_owned()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn worktrees_with_folders_of_the_same_name_are_told_apart() {
        let worktrees = [
            ("shop", "/dev/wt/feature/login", "feature/login"),
            ("shop", "/dev/wt/bugfix/login", "bugfix/login"),
            ("shop", "/dev/wt/cart", "cart"),
            // Two jobs in one worktree.
            ("shop", "/dev/wt/cart", "cart"),
            ("shop", "/a/x/pay", "a/x/pay"),
            ("shop", "/b/x/pay", "b/x/pay"),
            ("shop", "/b/y/pay", "y/pay"),
            ("shop", "/pay", "/pay"),
            ("shop", "/one/ab12/shop", "one/ab12/shop"),
            ("shop", "/two/ab12/shop", "two/ab12/shop"),
            ("shop", "/two/cd34/shop", "cd34/shop"),
            ("other", "/dev/other/login", "login"),
        ];
        let project = |(name, checkout, _): &(&str, &str, &str)| {
            Project::at(Path::new(checkout), name.to_string(), true)
        };
        let projects = Projects((0..).zip(worktrees.iter().map(project)).collect());
        for (id, (name, checkout, folder)) in (0..).zip(worktrees) {
            let place = projects.place(id, &format!("{checkout}/src/a"));
            assert_eq!(place, Some((name, folder.into(), "src/a".into())));
        }
    }
}
