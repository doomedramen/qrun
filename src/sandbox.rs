//! Whether a sandbox is the reason why this process may not use a file or the socket of qrun.
use std::ffi::CString;
use std::fs;
use std::io;
use std::os::unix::ffi::OsStrExt;
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Blame {
    Sandbox,
    /// A sandbox or something else: the system does not tell the two apart.
    Unclear,
    Other,
}

/// What `error` on `path` comes from.
pub fn blame(error: &io::Error, path: &Path) -> Blame {
    let Some(code) = error.raw_os_error() else {
        return Blame::Other;
    };
    // What is missing cannot be asked for, but the folder that it would be in.
    let access = path.ancestors().find_map(|p| match access(p) {
        Err(libc::ENOENT) => None,
        answer => Some(answer.err()),
    });
    decide(code, sandboxed(), access.flatten())
}

/// `reason`, with what to do about it if a sandbox is or may be to blame. An agent reads this and does
/// what it says.
pub fn explain(reason: &str, blame: Blame) -> String {
    let outside =
        "qrun has to be allowed to run outside the sandbox (ask the user if you cannot do that)";
    let (before, condition) = match blame {
        Blame::Sandbox => ("a sandbox blocks qrun: ", ""),
        Blame::Unclear => ("", "if this command runs in a sandbox, "),
        Blame::Other => return reason.to_string(),
    };
    format!("{before}{reason}; do not run the job without qrun; {condition}{outside}")
}

/// `sandboxed` is what the system says about this process, if it can say it. `access` is the error of
/// access(2) for the same file.
fn decide(code: i32, sandboxed: Option<bool>, access: Option<i32>) -> Blame {
    match (code, sandboxed) {
        // On macOS this is a sandbox, or a file that is locked or that the privacy settings protect.
        (libc::EPERM, Some(true)) => Blame::Sandbox,
        (libc::EPERM | libc::EACCES, Some(false)) => Blame::Other,
        // access(2) goes by owner, mode and attributes. The sandboxes of Linux do not change its answer.
        (libc::EPERM | libc::EACCES, _) if access == Some(code) => Blame::Other,
        (libc::EPERM | libc::EACCES, _) => Blame::Sandbox,
        // bubblewrap mounts everything read-only, but so do others.
        (libc::EROFS, None) => Blame::Unclear,
        _ => Blame::Other,
    }
}

/// Whether this process may write to `path`, which has to exist. The error is the system's number.
pub fn access(path: &Path) -> Result<(), i32> {
    let path = CString::new(path.as_os_str().as_bytes()).map_err(|_| libc::EINVAL)?;
    // SAFETY: the string is valid for the call and ends with a zero byte.
    match unsafe { libc::access(path.as_ptr(), libc::W_OK) } {
        0 => Ok(()),
        _ => Err(io::Error::last_os_error()
            .raw_os_error()
            .unwrap_or(libc::EIO)),
    }
}

#[cfg(target_os = "macos")]
type Check =
    unsafe extern "C" fn(libc::pid_t, *const libc::c_char, libc::c_int, ...) -> libc::c_int;

/// Apple does not document this function, so qrun has to start without it too.
#[cfg(target_os = "macos")]
fn sandbox_check() -> Option<Check> {
    // SAFETY: the name ends with a zero byte, and `Check` is the signature of the function. A null pointer
    // is `None`.
    unsafe {
        let function = libc::dlsym(libc::RTLD_DEFAULT, c"sandbox_check".as_ptr());
        std::mem::transmute::<*mut libc::c_void, Option<Check>>(function)
    }
}

/// Whether this process is in a sandbox, whatever that forbids. If the system does not say it any more, every
/// EPERM counts as a sandbox, which it nearly always is.
#[cfg(target_os = "macos")]
pub fn sandboxed() -> Option<bool> {
    // SAFETY: without an operation the function takes no more arguments.
    let ask = |check: Check| unsafe { check(libc::getpid(), std::ptr::null(), 0) != 0 };
    Some(sandbox_check().is_none_or(ask))
}

/// Linux has many kinds of sandbox, and no way to ask.
#[cfg(not(target_os = "macos"))]
pub fn sandboxed() -> Option<bool> {
    None
}

/// Whether the sandbox around this process kills what this command leaves behind, detached or not. True only
/// where that is certain: an ordinary container has process ids of its own too, but it goes on.
pub fn kills_what_is_left() -> bool {
    kills(std::process::id(), death_signal(), ancestors())
}

/// The kernel kills every process of a PID namespace with the first one. `above` has the command lines of
/// the processes above this one.
fn kills(pid: u32, death_signal: i32, mut above: impl Iterator<Item = Vec<u8>>) -> bool {
    // Codex has bubblewrap run the command itself as the first process, so nothing named `bwrap` is to be
    // seen. No container was found to set this signal.
    (pid == 1 && death_signal == libc::SIGKILL) || above.any(|c| is_deadly_bubblewrap(&c))
}

/// Whether this is a bubblewrap that has a PID namespace made and ends it with the command. Without
/// `--die-with-parent` it waits for everything in there.
fn is_deadly_bubblewrap(command_line: &[u8]) -> bool {
    let mut args = command_line.split(|b| *b == 0);
    let program = args.next().unwrap_or_default();
    // What follows `--` is the command that it runs.
    let options: Vec<_> = args.take_while(|a| a != b"--").collect();
    let has = |option: &str| options.contains(&option.as_bytes());
    program.rsplit(|b| *b == b'/').next() == Some(b"bwrap".as_slice())
        && has("--die-with-parent")
        && (has("--unshare-pid") || has("--unshare-all"))
}

/// The command lines of the processes above this one, as far as `/proc` shows them.
fn ancestors() -> impl Iterator<Item = Vec<u8>> {
    let parent = |pid: &str| {
        let status = fs::read(format!("/proc/{pid}/status")).ok()?;
        let status = String::from_utf8_lossy(&status);
        let parent = status.lines().find_map(|l| l.strip_prefix("PPid:"))?.trim();
        (parent != "0").then(|| parent.to_string())
    };
    std::iter::successors(parent("self"), move |pid| parent(pid))
        .map_while(|pid| fs::read(format!("/proc/{pid}/cmdline")).ok())
}

/// The signal that this process gets when its parent ends. 0 is none.
#[cfg(target_os = "linux")]
fn death_signal() -> i32 {
    let mut signal: libc::c_int = 0;
    // SAFETY: the call writes one int, to a valid address. If it fails, it writes nothing.
    unsafe { libc::prctl(libc::PR_GET_PDEATHSIG, &raw mut signal) };
    signal
}

#[cfg(not(target_os = "linux"))]
fn death_signal() -> i32 {
    0
}

#[cfg(test)]
mod tests {
    use super::*;
    use libc::{EACCES, ECONNREFUSED, ENOENT, EPERM, EROFS};
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn a_dead_daemon_is_no_sandbox() {
        for code in [ECONNREFUSED, ENOENT] {
            for sandboxed in [None, Some(false), Some(true)] {
                assert_eq!(decide(code, sandboxed, None), Blame::Other);
            }
        }
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn this_macos_can_be_asked() {
        assert!(sandbox_check().is_some());
    }

    #[test]
    fn macos_says_whether_there_is_a_sandbox() {
        assert_eq!(decide(EPERM, Some(true), Some(EPERM)), Blame::Sandbox);
        assert_eq!(decide(EPERM, Some(false), Some(EPERM)), Blame::Other);
        assert_eq!(decide(EACCES, Some(false), None), Blame::Other);
        // In a sandbox, but the owner or the mode of the file is the reason.
        assert_eq!(decide(EACCES, Some(true), Some(EACCES)), Blame::Other);
        assert_eq!(decide(EROFS, Some(true), Some(EROFS)), Blame::Other);
    }

    #[test]
    fn on_linux_a_sandbox_is_what_access_does_not_explain() {
        for code in [EPERM, EACCES] {
            assert_eq!(decide(code, None, None), Blame::Sandbox);
            assert_eq!(decide(code, None, Some(EROFS)), Blame::Sandbox);
            assert_eq!(decide(code, None, Some(ENOENT)), Blame::Sandbox);
            assert_eq!(decide(code, None, Some(code)), Blame::Other);
        }
        assert_eq!(decide(EROFS, None, Some(EROFS)), Blame::Unclear);
    }

    fn command_line(args: &[&str]) -> Vec<u8> {
        args.iter()
            .flat_map(|a| [a.as_bytes(), b"\0"].concat())
            .collect()
    }

    #[test]
    fn a_bubblewrap_that_ends_with_the_command_kills_what_is_left() {
        let kill = |args: &[&str]| {
            let above = [
                command_line(&["bash", "-c", "qrun submit -- x"]),
                command_line(args),
            ];
            kills(3, libc::SIGKILL, above.into_iter())
        };
        let (new, die) = ("--unshare-pid", "--die-with-parent");
        // As Claude Code calls it, and Codex where it cannot mount `/proc`.
        assert!(kill(&[
            "bwrap",
            "--new-session",
            die,
            "--ro-bind",
            "/",
            "/",
            new,
            "--",
            "bash"
        ]));
        assert!(kill(&[
            "/usr/bin/bwrap",
            "--as-pid-1",
            die,
            "--unshare-user",
            new,
            "--",
            "x"
        ]));
        assert!(kill(&["bwrap", "--unshare-all", die, "x"]));
        // It waits for what is left, or makes no PID namespace.
        assert!(!kill(&["bwrap", new, "--", "bash"]));
        assert!(!kill(&["bwrap", die, "--", "bash"]));
        // Options of something else, or read from a file.
        assert!(!kill(&["bwrap", new, "--", "x", die]));
        assert!(!kill(&["my-bwrap", new, die, "--", "x"]));
        assert!(!kill(&["bwrap", "--args", "9", "--", "x"]));
    }

    #[test]
    fn an_ordinary_container_kills_nothing() {
        // The first processes of Docker with and without `--init`, of a CI job, of a service and of WSL.
        for first in [
            &["bash"][..],
            &["/sbin/docker-init", "--", "sleep", "infinity"],
            &["tail", "-f", "/dev/null"],
            &["sshd: /usr/sbin/sshd -D [listener] 0 of 10-100 startups"],
            &["/init"],
            &["/sbin/init"],
            &[],
        ] {
            assert!(!kills(7, 0, [command_line(first)].into_iter()), "{first:?}");
        }
        // `docker run IMAGE qrun run -- CMD`, and a parent that has qrun end with it.
        assert!(!kills(1, 0, std::iter::empty()));
        assert!(!kills(7, libc::SIGKILL, std::iter::empty()));
    }

    #[test]
    fn a_command_that_is_the_first_process_and_ends_with_its_parent_takes_all_with_it() {
        assert!(kills(1, libc::SIGKILL, std::iter::empty()));
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn linux_shows_the_processes_above() {
        let above: Vec<_> = ancestors().collect();
        let parent = format!("/proc/{}/cmdline", std::os::unix::process::parent_id());
        assert_eq!(above.first(), Some(&fs::read(parent).unwrap()));
    }

    /// As for a folder of somebody else: what is missing there is judged by the folder.
    #[test]
    fn a_folder_that_is_closed_by_its_mode_is_no_sandbox() {
        let dir = std::env::temp_dir().join(format!("qrun-unit-closed-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let eacces = io::Error::from_raw_os_error(EACCES);
        std::fs::set_permissions(&dir, PermissionsExt::from_mode(0o500)).unwrap();
        let closed = blame(&eacces, &dir.join("a/lock"));
        std::fs::set_permissions(&dir, PermissionsExt::from_mode(0o700)).unwrap();
        std::fs::remove_dir(&dir).unwrap();
        assert_eq!(closed, Blame::Other);
    }
}
