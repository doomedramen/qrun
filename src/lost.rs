//! Finding a daemon on Linux whose directory or files were deleted or moved while it runs. Its lock and its socket are
//! gone from the path, and unlike launchd, nothing that qrun could ask knows its process.
//!
//! Also what a running daemon knows of its user and the user database does not say any more.
use crate::config;
use std::ffi::OsStr;
use std::fs;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

/// Set for a daemon whose `HOME` is the folder that the user database names. Other versions of qrun read it too.
pub const HOME_OF_USER: &str = "QRUN_HOME_OF_USER";

/// The path without links. What does not exist at its end stays as it is: the directory of a daemon can be gone.
pub fn canonical(path: &Path) -> Option<PathBuf> {
    path.ancestors().find_map(|there| {
        let gone = path.strip_prefix(there).ok()?;
        let there = there.canonicalize().ok()?;
        // Not `join`, which ends the path with a slash if nothing is gone.
        Some(there.components().chain(gone.components()).collect())
    })
}

/// The process id of a living daemon of this user that was started for `dir`.
pub fn daemon(dir: &Path) -> Option<u32> {
    let dir = canonical(dir)?;
    let me = me()?;
    processes().find(|pid| is_daemon_of(me, *pid, &dir))
}

/// The home folder of this user, if a daemon runs that was started when the user database named it.
///
/// Not the `HOME` of any other daemon: a user whom the database does not know has a queue for each `HOME`.
pub fn home_of_user() -> Option<PathBuf> {
    let me = me()?;
    processes().find_map(|pid| {
        let process = Path::new("/proc").join(pid.to_string());
        let home = named_home(&environment(me, &process)?)?;
        sees(&process, &home.canonicalize().ok()?).then_some(home)
    })
}

/// Empty on macOS, which has no `/proc`.
fn processes() -> impl Iterator<Item = u32> {
    let entries = fs::read_dir("/proc").into_iter().flatten().flatten();
    entries.filter_map(|entry| entry.file_name().to_str()?.parse().ok())
}

/// Whether the process that has this number here is a daemon of this user that was started for `dir`, a canonical path.
/// In another container the same process has another number, and the same number is another process.
pub fn is_daemon_for(pid: u32, dir: &Path) -> bool {
    me().is_some_and(|me| is_daemon_of(me, pid, dir))
}

fn is_daemon_of(me: u32, pid: u32, dir: &Path) -> bool {
    let process = Path::new("/proc").join(pid.to_string());
    environment(me, &process).is_some_and(|e| was_started_for(&e, dir)) && sees(&process, dir)
}

fn owner(path: &Path) -> Option<u32> {
    fs::metadata(path).ok().map(|m| m.uid())
}

/// The owner of this process, as `/proc` has it for the others too.
fn me() -> Option<u32> {
    owner(Path::new("/proc/self"))
}

/// The variables of a process, if it is a daemon of the user `me`.
fn environment(me: u32, process: &Path) -> Option<Vec<u8>> {
    let is_own = owner(process) == Some(me)
        && fs::read(process.join("cmdline")).is_ok_and(|c| is_daemon(&c));
    is_own.then(|| fs::read(process.join("environ")).ok())?
}

/// Every version of qrun starts it with the path of its own program and `daemon`. The name has to be `qrun`, or
/// begin with `qrun-` as `qrun-previous` does: other programs have a `daemon` too, and one of them would stop all work.
fn is_daemon(command_line: &[u8]) -> bool {
    let mut args = command_line.split(|b| *b == 0);
    let program = args.next().unwrap_or_default();
    let name = program.rsplit(|b| *b == b'/').next().unwrap_or_default();
    (name == b"qrun" || name.starts_with(b"qrun-")) && args.eq([&b"daemon"[..], b""])
}

/// Whether the daemon with these variables was started for `dir`, a canonical path.
fn was_started_for(environment: &[u8], dir: &Path) -> bool {
    let variable = |name| variable(environment, name);
    let home = variable("HOME").unwrap_or_default();
    let its_dir = config::daemon_dir_of(variable("QRUN_HOME"), &home);
    its_dir.is_absolute() && canonical(&its_dir).is_some_and(|d| d == dir)
}

/// The home folder that the user database named for the daemon with these variables, if its queue lies there.
fn named_home(environment: &[u8]) -> Option<PathBuf> {
    let variable = |name| variable(environment, name);
    if variable("QRUN_HOME").is_some() {
        return None;
    }
    variable(HOME_OF_USER)?;
    variable("HOME").filter(|home| home.is_absolute())
}

/// Whether the process sees the same folder at `dir`, a canonical path. A container can have another one there. If it
/// is gone, the folder counts that it was in.
fn sees(process: &Path, dir: &Path) -> bool {
    let identity = |path: &Path| fs::metadata(path).ok().map(|m| (m.dev(), m.ino()));
    let here = dir.ancestors().find_map(|d| Some((d, identity(d)?)));
    here.is_some_and(|(dir, here)| {
        let there = process
            .join("root")
            .join(dir.strip_prefix("/").unwrap_or(dir));
        identity(&there) == Some(here)
    })
}

/// A variable from `/proc/PID/environ`. An empty one counts as not set.
fn variable(environment: &[u8], name: &str) -> Option<PathBuf> {
    environment.split(|b| *b == 0).find_map(|v| {
        let value = v.strip_prefix(name.as_bytes())?.strip_prefix(b"=")?;
        (!value.is_empty()).then(|| OsStr::from_bytes(value).into())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_daemon_itself_is_taken_for_one() {
        for own in [
            &b"/opt/a b/qrun\0daemon\0"[..],
            b"/x/qrun-previous\0daemon\0",
        ] {
            assert!(is_daemon(own), "{}", String::from_utf8_lossy(own));
        }
        for other in [
            &b""[..],
            b"qrun\0",
            b"daemon\0",
            b"/opt/qrun/other\0daemon\0",
            b"/opt/qrunner\0daemon\0",
            b"qrun\0detach-daemon\0",
            b"qrun\0run\0--\0daemon\0",
            b"qrun\0daemon\0x\0",
        ] {
            assert!(!is_daemon(other), "{}", String::from_utf8_lossy(other));
        }
    }

    #[test]
    fn a_path_keeps_its_end_that_is_gone() {
        let base = std::env::temp_dir().join(format!("qrun-unit-gone-{}", std::process::id()));
        fs::create_dir(&base).unwrap();
        let real = base.canonicalize().unwrap();
        fs::create_dir(base.join("real")).unwrap();
        std::os::unix::fs::symlink("real", base.join("link")).unwrap();
        let found = ["link", "link/a", "link/a/b"].map(|p| canonical(&base.join(p)).unwrap());
        let _ = fs::remove_dir_all(&base);
        let expected = ["real", "real/a", "real/a/b"].map(|p| real.join(p));
        // As text, because a path is equal to the same one with a slash at its end, and launchd's label is not.
        assert_eq!(
            found.map(PathBuf::into_os_string),
            expected.map(PathBuf::into_os_string)
        );
    }

    #[test]
    fn a_variable_is_found_by_its_whole_name() {
        let environment = b"MY_QRUN_HOME=/a\0QRUN_HOMES=/b\0HOME=\0QRUN_HOME=/c=d\0";
        assert_eq!(variable(environment, "QRUN_HOME"), Some("/c=d".into()));
        assert_eq!(variable(environment, "HOME"), None);
        assert_eq!(variable(environment, "PATH"), None);
    }

    #[test]
    fn a_home_counts_only_if_the_user_database_named_it() {
        let named = |environment: &str| named_home(environment.replace(' ', "\0").as_bytes());
        let home = Some(PathBuf::from("/home/me"));
        assert_eq!(named("HOME=/home/me QRUN_HOME_OF_USER=1 "), home);
        for other in [
            "HOME=/home/me ",
            "HOME=/home/me QRUN_HOME_OF_USER= ",
            "HOME=/home/me QRUN_HOME_OF_USER=1 QRUN_HOME=/q ",
            "HOME=me QRUN_HOME_OF_USER=1 ",
            "QRUN_HOME_OF_USER=1 ",
        ] {
            assert_eq!(named(other), None, "{other}");
        }
    }
}
