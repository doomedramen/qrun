//! Finding a daemon on Linux whose directory or files were deleted or moved while it runs. Its lock and its socket are
//! gone from the path, and unlike launchd, nothing that qrun could ask knows its process.
use crate::config;
use std::ffi::OsStr;
use std::fs;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

/// The process id of a living daemon of this user that was started for `dir`, which has to exist by now.
pub fn daemon(dir: &Path) -> Option<u32> {
    let dir = dir.canonicalize().ok()?;
    fs::read_dir("/proc").ok()?.flatten().find_map(|entry| {
        let pid = entry.file_name().to_str()?.parse().ok()?;
        is_daemon_for(pid, &dir).then_some(pid)
    })
}

/// Whether the process that has this number here is a daemon of this user that was started for `dir`, a canonical path.
/// In another container the same process has another number, and the same number is another process.
pub fn is_daemon_for(pid: u32, dir: &Path) -> bool {
    let process = Path::new("/proc").join(pid.to_string());
    let owner = |path: &Path| fs::metadata(path).ok().map(|m| m.uid());
    let me = owner(Path::new("/proc/self"));
    me.is_some()
        && owner(&process) == me
        && fs::read(process.join("cmdline")).is_ok_and(|c| is_daemon(&c))
        && has_dir(&process, dir)
}

/// Every version of qrun starts it with the path of its own program and `daemon`. The name has to be `qrun`, or
/// begin with `qrun-` as `qrun-previous` does: other programs have a `daemon` too, and one of them would stop all work.
fn is_daemon(command_line: &[u8]) -> bool {
    let mut args = command_line.split(|b| *b == 0);
    let program = args.next().unwrap_or_default();
    let name = program.rsplit(|b| *b == b'/').next().unwrap_or_default();
    (name == b"qrun" || name.starts_with(b"qrun-")) && args.eq([&b"daemon"[..], b""])
}

/// Whether a daemon was started for `dir`, a canonical path. A container can have another folder at the same path,
/// so the process has to see the same one there.
fn has_dir(process: &Path, dir: &Path) -> bool {
    let Ok(environment) = fs::read(process.join("environ")) else {
        return false;
    };
    let variable = |name| variable(&environment, name);
    let home = variable("HOME").unwrap_or_default();
    let its_dir = config::daemon_dir_of(variable("QRUN_HOME"), &home);
    let there = process
        .join("root")
        .join(dir.strip_prefix("/").unwrap_or(dir));
    let identity = |path: &Path| fs::metadata(path).ok().map(|m| (m.dev(), m.ino()));
    its_dir.is_absolute()
        && its_dir.canonicalize().is_ok_and(|d| d == dir)
        && identity(&there).is_some_and(|i| Some(i) == identity(dir))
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
    fn a_variable_is_found_by_its_whole_name() {
        let environment = b"MY_QRUN_HOME=/a\0QRUN_HOMES=/b\0HOME=\0QRUN_HOME=/c=d\0";
        assert_eq!(variable(environment, "QRUN_HOME"), Some("/c=d".into()));
        assert_eq!(variable(environment, "HOME"), None);
        assert_eq!(variable(environment, "PATH"), None);
    }
}
