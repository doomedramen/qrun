//! Whether the folders of the queue belong to another user. The daemon runs what the queue file there says, so
//! whoever owns them could run commands as this user.
use crate::config;
use crate::fmt::one_line;
use crate::pueue::{Error, Result};
use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

/// An error if the cache folder (which is `QRUN_HOME`, if that is set) or the daemon's folder is that of another user.
/// Asked before a command touches either, and again whenever it is about to take the lock, to talk to a daemon or to
/// be one: a `run` can wait for hours.
pub fn check() -> Result<()> {
    // SAFETY: geteuid has no preconditions and cannot fail.
    let me = unsafe { libc::geteuid() };
    for dir in [config::cache_dir(), config::daemon_dir()] {
        if let Some(owner) = stranger(&dir, me) {
            return Err(refusal(&dir, owner, me));
        }
    }
    Ok(())
}

/// The owner of a folder, if `me` must not use it. If it is a link, both its owner and that of the folder count: who
/// owns the link can make it lead elsewhere at any time. Nothing is said of a folder that is missing or
/// cannot be looked at: the command that needs it tells why.
fn stranger(dir: &Path, me: u32) -> Option<u32> {
    // With a `/` at its end the path of a link would mean the folder.
    let dir: PathBuf = dir.components().collect();
    let found = [fs::symlink_metadata(&dir), fs::metadata(&dir)];
    let mut owners = found.into_iter().flatten().map(|m| m.uid());
    owners.find(|owner| !may_own(*owner, me))
}

/// Root can do everything as `me` anyway, and in containers a folder is often root's.
fn may_own(owner: u32, me: u32) -> bool {
    owner == me || owner == 0
}

/// Whether the disk that holds `path` ignores who owns a file, as macOS mounts disk images and external disks, and
/// launchd therefore takes no definition from it. Seen with APFS and ExFAT; from such a disk with HFS+ it takes one.
#[cfg(target_os = "macos")]
pub fn keeps_launchd_out(path: &Path) -> bool {
    use std::os::unix::ffi::OsStrExt;
    let Ok(path) = std::ffi::CString::new(path.as_os_str().as_bytes()) else {
        return false;
    };
    let mut disk = std::mem::MaybeUninit::<libc::statfs>::uninit();
    // SAFETY: the string ends with a zero byte, and `disk` is read only if the call has filled it.
    let disk = unsafe {
        if libc::statfs(path.as_ptr(), disk.as_mut_ptr()) != 0 {
            return false;
        }
        disk.assume_init()
    };
    let hfs = disk
        .f_fstypename
        .iter()
        .map(|c| *c as u8)
        .take(4)
        .eq(*b"hfs\0");
    disk.f_flags & libc::MNT_IGNORE_OWNERSHIP as u32 != 0 && !hfs
}

#[cfg(not(target_os = "macos"))]
pub fn keeps_launchd_out(_: &Path) -> bool {
    false
}

/// The user `nobody`, on Linux and on macOS. In a user namespace, and on some network disks, it stands for every owner
/// that is not known there.
const NOBODY: [u32; 2] = [65534, u32::MAX - 1];

fn refusal(dir: &Path, owner: u32, me: u32) -> Error {
    let dir = dir.display();
    // Nobody can become the owner that is meant.
    let (name, become_them) = match NOBODY.contains(&owner) {
        true => (" (nobody)", ""),
        false => ("", "run qrun as that user, or "),
    };
    let line = format!(
        "qrun: cannot use {dir}: it belongs to user {owner}{name}, not to you (user {me}), and its owner could run commands \
         as you; {become_them}set QRUN_HOME to a folder on a local disk that does not exist yet: qrun \
         makes it, with a queue of its own"
    );
    Error {
        code: Error::DAEMON,
        msg: one_line(&line),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_user_and_root_may_own_a_folder() {
        assert!(may_own(1000, 1000));
        assert!(may_own(0, 1000));
        assert!(may_own(0, 0));
        assert!(!may_own(1001, 1000));
        assert!(!may_own(65534, 1000));
        // Root in the folder of an ordinary user, who could then run commands as root.
        assert!(!may_own(1000, 0));
    }

    /// The tests have one user, so the files are theirs, and who asks is somebody else.
    #[test]
    fn a_folder_or_a_link_of_another_user_is_found() {
        // SAFETY: geteuid has no preconditions and cannot fail.
        let owner = unsafe { libc::geteuid() };
        let me = owner + 1;
        let base = std::env::temp_dir().join(format!("qrun-unit-owner-{}", std::process::id()));
        fs::create_dir(&base).unwrap();
        let link = |name: &str, to: &Path| {
            let link = base.join(name);
            std::os::unix::fs::symlink(to, &link).unwrap();
            link
        };
        let to_folder = link("to-folder", &base);
        let to_root = link("to-root", Path::new("/"));
        let with_slash = PathBuf::from(format!("{}/", to_root.display()));
        let missing = base.join("missing");
        let found = [&base, &to_folder, &to_root, &with_slash].map(|p| stranger(p, me));
        let own = [&base, &to_folder, &to_root].map(|p| stranger(p, owner));
        let nothing = stranger(&missing, me);
        let root = stranger(Path::new("/"), me);
        fs::remove_dir_all(&base).unwrap();

        // What is root's is refused to nobody.
        let expected = (owner != 0).then_some(owner);
        assert_eq!(found, [expected; 4]);
        assert_eq!(own, [None; 3]);
        assert_eq!((nothing, root), (None, None));
    }

    #[test]
    fn the_refusal_is_one_line_with_the_folder_its_owner_and_a_way_out() {
        let e = refusal(Path::new("/tmp/a\nb"), 1001, 1000);
        assert_eq!(e.code, Error::DAEMON);
        assert_eq!(e.msg.lines().count(), 1, "{}", e.msg);
        for part in ["/tmp/a", "user 1001", "user 1000", "QRUN_HOME"] {
            assert!(e.msg.contains(part), "{}", e.msg);
        }
        assert!(e.msg.contains("run qrun as that user"), "{}", e.msg);
        let nobody = refusal(Path::new("/tmp/a"), 65534, 0).msg;
        assert!(nobody.contains("user 65534 (nobody), "), "{nobody}");
        assert!(!nobody.contains("as that user"), "{nobody}");
        assert!(nobody.contains("QRUN_HOME"), "{nobody}");
    }
}
