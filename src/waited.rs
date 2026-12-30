//! Whether somebody waited for a task, and nobody does now (docs/features/status.md, "The mark").
//!
//! A task that `run` or `submit` queues gets a file of its own, `waited/ID`, before the daemon has it. It is empty
//! until the first `run` or `wait` waits for the task, and each one that does keeps it locked. The system ends the
//! lock with the process, however that ends. A wait that ends by itself deletes the file.
//!
//! So a file with something in it and without a lock says that each wait was stopped. Whatever goes wrong here
//! leaves no file, or an empty one, and that says nothing. Nobody is refused or held up: the locks are shared, and
//! `status` asks for them without taking one (`F_GETLK`; std has only locks that would have to be tried). No process
//! id is read, so it does not matter that ids are given again, or that a container has its own.
use crate::config;
use crate::daemon;
use libc::c_int;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::os::fd::AsRawFd;
use std::path::{Path, PathBuf};

fn path(id: u64) -> PathBuf {
    config::waited().join(id.to_string())
}

/// Take (`F_SETLK`) or look for (`F_GETLK`) a lock of `fcntl` on the whole file. `Ok(true)` from a look: there is
/// none in the way of this kind.
fn lock(file: &File, what: c_int, kind: c_int) -> io::Result<bool> {
    // SAFETY: a `flock` of zeros is valid and means the whole file, and the number is that of an open file.
    unsafe {
        let mut lock: libc::flock = std::mem::zeroed();
        lock.l_type = kind as _;
        lock.l_whence = libc::SEEK_SET as _;
        match libc::fcntl(file.as_raw_fd(), what, &raw mut lock) {
            -1 => Err(io::Error::last_os_error()),
            _ => {
                let none: libc::c_short = libc::F_UNLCK as _;
                Ok(lock.l_type == none)
            }
        }
    }
}

/// To be called before the daemon gets the new task, so that no wait can come before the file. Without one, as for
/// a task of an older qrun, nothing is ever said about the task.
pub fn expect(id: u64) {
    // Not `create_dir_all`: a daemon's directory that was moved away must not be made again.
    let _ = fs::create_dir(config::waited());
    let _ = File::create(path(id));
}

/// A wait that goes on. Dropped when it ends by itself, and not when a signal ends this process. There is
/// one at a time: the lock ends as soon as this process closes the same file, also if it had opened it twice.
pub struct Waiting {
    id: u64,
    _file: File,
}

impl Waiting {
    pub fn begin(id: u64) -> Option<Waiting> {
        let path = path(id);
        let all = OpenOptions::new().read(true).append(true).open(&path);
        // In a sandbox that forbids to write there, the lock still shows that somebody waits.
        let file = all.or_else(|_| File::open(&path)).ok();
        let locked = |f: &File| lock(f, libc::F_SETLK, libc::F_RDLCK as _).is_ok();
        let Some(mut file) = file.filter(locked) else {
            // `status` would not see this wait.
            forget(id);
            return None;
        };
        // Only now: from here on the file without a lock means a wait that was stopped.
        if file.metadata().is_ok_and(|m| m.len() == 0) {
            let _ = file.write_all(b"waited\n");
        }
        Some(Waiting { id, _file: file })
    }
}

impl Drop for Waiting {
    fn drop(&mut self) {
        forget(self.id);
    }
}

/// Whether each wait for this task was stopped, and there was one. False if that is not certain.
pub fn nobody_waits(id: u64) -> bool {
    let Ok(file) = File::open(path(id)) else {
        return false;
    };
    file.metadata().is_ok_and(|m| m.len() > 0)
        && lock(&file, libc::F_GETLK, libc::F_WRLCK as _).unwrap_or(false)
}

pub fn forget(id: u64) {
    let _ = fs::remove_file(path(id));
}

/// Delete the files of all tasks but these, which are all that the daemon has. The caller holds the lock of qrun,
/// so nobody is about to queue another one. An older qrun that collects a task leaves its file behind.
pub fn forget_all_but(ids: &[u64]) {
    delete_all_but(&config::waited(), ids);
}

/// Of a directory with a file for each task, named by its id. Anything else in it stays.
pub fn delete_all_but(dir: &Path, ids: &[u64]) {
    for file in fs::read_dir(dir).into_iter().flatten().flatten() {
        let name = file.file_name();
        let id = name.to_str().and_then(|n| n.parse().ok());
        // Not `007`, which is a number too.
        let id = id.filter(|id: &u64| *id.to_string() == *name);
        let is_own = || file.metadata().is_ok_and(|m| daemon::is_own_file(&m));
        if id.is_some_and(|id| !ids.contains(&id)) && is_own() {
            let _ = fs::remove_file(file.path());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_files_of_tasks_that_are_gone_are_deleted() {
        let dir = std::env::temp_dir().join(format!("qrun-unit-waited-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        for name in ["7", "8", "007", "+9", "notes", "9.txt"] {
            fs::write(dir.join(name), "").unwrap();
        }
        std::os::unix::fs::symlink("notes", dir.join("10")).unwrap();
        fs::create_dir(dir.join("11")).unwrap();
        delete_all_but(&dir, &[8]);
        let files = fs::read_dir(&dir).unwrap().flatten();
        let mut left: Vec<_> = files.map(|f| f.file_name()).collect();
        left.sort();
        let _ = fs::remove_dir_all(&dir);
        assert_eq!(left, ["+9", "007", "10", "11", "8", "9.txt", "notes"]);
    }
}
