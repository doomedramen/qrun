//! Whether a sandbox is the reason why this process may not use a file or the socket of qrun.
use std::ffi::CString;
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
