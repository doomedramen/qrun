//! Finding a daemon on Linux whose directory or files were deleted or moved while it runs. Its lock and its socket are
//! gone from the path, and unlike launchd, nothing that qrun could ask knows its process.
//!
//! On both systems: where the directory of a daemon is now, which works in it (`config::enter`).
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
/// The directory that a daemon was started for, without links. `HOME` and `QRUN_HOME` can lead to another one later. Only
/// on Linux: launchd has a label for each directory.
pub const DAEMON_DIR: &str = "QRUN_DAEMON_DIR";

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

fn identity(path: &Path) -> Option<(u64, u64)> {
    fs::metadata(path).ok().map(|m| (m.dev(), m.ino()))
}

/// Where the directory of the daemon `pid` is now, if that is not at `dir` any more. `None` also if nobody can tell, as
/// for a daemon of a qrun from before 2026-12-30, which works in `/`, and if the directory was deleted.
pub fn moved_to(pid: u32, dir: &Path) -> Option<PathBuf> {
    let now = working_dir(pid)?;
    // The daemon writes its number there, and nothing else does.
    let holder = fs::read_to_string(now.join("daemon.lock")).ok()?;
    let is_its_own = holder.parse() == Ok(pid);
    (is_its_own && identity(&now) != identity(dir)).then_some(now)
}

#[cfg(target_os = "macos")]
fn working_dir(pid: u32) -> Option<PathBuf> {
    // SAFETY: all of it is numbers, for which zero is a value.
    let mut info: libc::proc_vnodepathinfo = unsafe { std::mem::zeroed() };
    let size = size_of_val(&info) as libc::c_int;
    let flavor = libc::PROC_PIDVNODEPATHINFO;
    // SAFETY: the pointer is to a place of the size that the call is told.
    let got = unsafe { libc::proc_pidinfo(pid as i32, flavor, 0, (&raw mut info).cast(), size) };
    if got != size {
        return None;
    }
    // libc has the path as 32 pieces of 32 bytes.
    let path = info.pvi_cdir.vip_path.as_flattened();
    let path: Vec<u8> = path
        .iter()
        .map(|c| *c as u8)
        .take_while(|c| *c != 0)
        .collect();
    (!path.is_empty()).then(|| OsStr::from_bytes(&path).into())
}

#[cfg(not(target_os = "macos"))]
fn working_dir(pid: u32) -> Option<PathBuf> {
    fs::read_link(format!("/proc/{pid}/cwd")).ok()
}

/// A path to the working directory of this process that goes on leading there when the directory is moved, for its
/// children. `None` where there is none.
pub fn way_to_working_dir() -> Option<PathBuf> {
    let here = fs::metadata(".").ok()?;
    let way = if cfg!(target_os = "macos") {
        // Not every file system has it.
        PathBuf::from(format!("/.vol/{}/{}", here.dev(), here.ino()))
    } else {
        // Not the process id: `/proc` can be that of another PID namespace.
        Path::new("/proc")
            .join(fs::read_link("/proc/self").ok()?)
            .join("cwd")
    };
    (identity(&way) == Some((here.dev(), here.ino()))).then_some(way)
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
    let Some(environment) = environment(me, &process) else {
        return false;
    };
    // The second one also counts for a directory that was moved to `dir`.
    was_started_for(&environment, dir) && sees(&process, dir) || works_in(&process, dir)
}

/// Whether the working directory of the process is `dir`. A daemon works in its own.
fn works_in(process: &Path, dir: &Path) -> bool {
    let there = identity(&process.join("cwd"));
    there.is_some() && there == identity(dir)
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
    if let Some(its_dir) = variable(DAEMON_DIR) {
        // As it is: a link that is in it by now leads to the directory of another daemon.
        return its_dir == dir;
    }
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
    fn a_daemon_is_that_of_the_directory_it_was_started_for_whatever_a_link_says() {
        let base = std::env::temp_dir().join(format!("qrun-unit-for-{}", std::process::id()));
        for dir in ["1/daemon", "2/daemon"] {
            fs::create_dir_all(base.join(dir)).unwrap();
        }
        let real = base.canonicalize().unwrap();
        std::os::unix::fs::symlink("2", base.join("link")).unwrap();
        let link = base.join("link");
        let older = format!("QRUN_HOME={}\0", link.display());
        let newer = format!("{older}{DAEMON_DIR}={}\0", real.join("1/daemon").display());
        let found = [older, newer].map(|environment| {
            ["1/daemon", "2/daemon"].map(|d| was_started_for(environment.as_bytes(), &real.join(d)))
        });
        let _ = fs::remove_dir_all(&base);
        assert_eq!(found, [[false, true], [true, false]]);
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
