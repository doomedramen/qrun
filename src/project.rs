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
                    if !place.iter().any(|part| part == "modules") || linked.is_worktree {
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

    /// Where in the project the job with this directory runs: the folder of the worktree, or `.` for that of
    /// the repository, and the path below it.
    pub fn place(&self, dir: &str) -> Option<(String, String)> {
        let checkout = Path::new(&self.checkout);
        let below = Path::new(dir).strip_prefix(checkout).ok()?;
        let folder = match name(checkout) {
            _ if !self.is_worktree => ".".into(),
            // Some tools give each worktree the name of the project, in a folder of its own.
            same if same == self.name => format!("{}/{same}", name(checkout.parent()?)),
            other => other,
        };
        Some((folder, below.to_string_lossy().into_owned()))
    }

    /// To be called before the daemon gets a new task.
    pub fn note(&self, id: u64) {
        let v = json!({"name": self.name, "checkout": self.checkout, "worktree": self.is_worktree});
        let _ = fs::create_dir_all(config::projects());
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

    pub fn get(&self, id: u64) -> Option<&Project> {
        self.0.get(&id)
    }
}
