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

const OUTSIDE: &str =
    "qrun has to be allowed to run outside the sandbox (ask the user if you cannot do that)";

/// `reason`, with what to do about it if a sandbox is or may be to blame. An agent reads this and does
/// what it says.
pub fn explain(reason: &str, blame: Blame) -> String {
    let (before, condition) = match blame {
        Blame::Sandbox => ("a sandbox blocks qrun: ", ""),
        Blame::Unclear => ("", "if this command runs in a sandbox, "),
        Blame::Other => return reason.to_string(),
    };
    format!("{before}{reason}; do not run the job without qrun; {condition}{OUTSIDE}")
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

/// What a sandbox does to a process that this command leaves behind, detached or not.
#[derive(Debug, PartialEq)]
pub enum Fate {
    /// It is killed when this command ends.
    Killed,
    /// So it is, but only because this command is process 1 of an ordinary container. A command that waits for
    /// its job loses nothing by that.
    KilledWithProcess1,
    /// It is killed when the sandbox ends. That can be a shell around this command, or a whole session.
    Unsure,
    /// Nothing says that it is killed. An ordinary container has process ids of its own too, but it goes on.
    LivesOn,
}

/// `waits` says that this command goes on until its job has ended, or leaves none.
pub fn fate(waits: bool) -> Fate {
    match decide_fate(std::process::id(), death_signal(), ancestors()) {
        Fate::KilledWithProcess1 if waits => Fate::LivesOn,
        fate => fate,
    }
}

/// The kernel kills every process of a PID namespace with the first one. `above` has the command lines of
/// the processes above this one, the parent first.
fn decide_fate(pid: u32, death_signal: i32, above: impl Iterator<Item = Vec<u8>>) -> Fate {
    let mut above = above.map(|c| is_deadly_bubblewrap(&c));
    let parent = above.next() == Some(true);
    // bubblewrap sets this signal for the one command that it runs and ends with. No other process in there
    // has it, also none that lost its parent and so became a child of bubblewrap. Codex has the command run
    // as the first process, and nothing named `bwrap` is to be seen. No container was found to set the signal.
    if death_signal == libc::SIGKILL && (pid == 1 || parent) {
        Fate::Killed
    } else if pid == 1 {
        Fate::KilledWithProcess1
    } else if parent || above.any(|deadly| deadly) {
        Fate::Unsure
    } else {
        Fate::LivesOn
    }
}

/// For whoever has started a daemon whose `fate` is unsure.
pub fn ends_with_the_sandbox() -> String {
    format!(
        "qrun: the daemon runs inside this sandbox, and is killed with its jobs when the sandbox ends; if that \
         is when this command ends, {OUTSIDE}\n"
    )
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
        let start = "why; do not run the job without qrun; if this command runs in a sandbox, qrun has to be";
        assert!(explain("why", Blame::Unclear).starts_with(start));
    }

    fn command_line(args: &[&str]) -> Vec<u8> {
        args.iter()
            .flat_map(|a| [a.as_bytes(), b"\0"].concat())
            .collect()
    }

    fn under(death_signal: i32, above: &[&[&str]]) -> Fate {
        decide_fate(3, death_signal, above.iter().map(|c| command_line(c)))
    }

    const CLAUDE: &[&str] = &[
        "bwrap",
        "--new-session",
        "--die-with-parent",
        "--unshare-pid",
        "--",
        "bash",
    ];

    #[test]
    fn what_the_command_of_bubblewrap_leaves_is_killed() {
        let fate = |args: &[&str]| under(libc::SIGKILL, &[args]);
        let (new, die) = ("--unshare-pid", "--die-with-parent");
        assert_eq!(fate(CLAUDE), Fate::Killed);
        for deadly in [
            // Codex, where it cannot mount `/proc`.
            &["/usr/bin/bwrap", "--as-pid-1", die, new, "--", "x"][..],
            &["bwrap", "--unshare-all", die, "x"],
        ] {
            assert_eq!(fate(deadly), Fate::Killed, "{deadly:?}");
        }
        for other in [
            // It waits for what is left, or makes no PID namespace.
            &["bwrap", new, "--", "bash"][..],
            &["bwrap", die, "--", "bash"],
            // Options of something else, or read from a file.
            &["bwrap", new, "--", "x", die],
            &["my-bwrap", new, die, "--", "x"],
            &["bwrap", "--args", "9", "--", "x"],
        ] {
            assert_eq!(fate(other), Fate::LivesOn, "{other:?}");
        }
    }

    #[test]
    fn a_session_in_bubblewrap_may_go_on_after_the_command() {
        let shell = &["bash", "-c", "qrun submit -- x; qrun wait 0"][..];
        assert_eq!(under(0, &[shell, CLAUDE]), Fate::Unsure);
        // Something between them that has its child end with it.
        assert_eq!(under(libc::SIGKILL, &[shell, CLAUDE]), Fate::Unsure);
        // Left by a shell that has ended: `(qrun submit -- x &)`.
        assert_eq!(under(0, &[CLAUDE]), Fate::Unsure);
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
            assert_eq!(under(0, &[first]), Fate::LivesOn, "{first:?}");
        }
        // A parent that has qrun end with it.
        assert_eq!(under(libc::SIGKILL, &[]), Fate::LivesOn);
    }

    #[test]
    fn a_command_that_is_the_first_process_takes_all_with_it() {
        let fate = |death_signal| decide_fate(1, death_signal, std::iter::empty());
        assert_eq!(fate(libc::SIGKILL), Fate::Killed);
        // `docker run IMAGE qrun submit -- CMD`.
        assert_eq!(fate(0), Fate::KilledWithProcess1);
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
