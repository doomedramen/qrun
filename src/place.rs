//! Where a daemon runs, for commands and daemons elsewhere: containers and sandboxes can share a `QRUN_HOME`, and with it
//! a queue. A job runs with the files and the process ids of its daemon, and neither has to be those of the command
//! ([decision](../docs/decisions/2026-12-30-containers-share-a-queue-only-with-the-same-folder.md)).
//!
//! A daemon on Linux keeps two files for this next to the records of its jobs (`jobs`):
//!
//! - `mounts`: its `/proc/self/mountinfo`. By it a command tells whether a path is the same folder there.
//! - `alive`: locked by the daemon and, because they inherit the descriptor, by all that its jobs start. Such a lock
//!   counts in every PID namespace of the machine, and ends with the last process that has it.
//!
//! macOS has neither containers nor PID namespaces, and no such file.
use std::collections::BTreeSet;
use std::ffi::OsString;
use std::fs::{self, File, OpenOptions, TryLockError};
use std::io::{self, Read, Seek};
use std::os::fd::AsRawFd;
use std::os::unix::ffi::OsStringExt;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::time::Duration;

const MOUNTS: &str = "mounts";
const ALIVE: &str = "alive";
const OWN_MOUNTS: &str = "/proc/self/mountinfo";
/// A machine can mount and unmount all the time, as one with many containers does.
const MOUNTS_PAUSE: Duration = Duration::from_millis(100);
/// The number of the inherited descriptor, or the next free one: a script of a job can use the low ones for itself.
const HIGH: i32 = 100;
/// Where the programs of a system are. A sandbox makes a `/` of its own, but shows these.
const SYSTEM: [&str; 3] = ["/", "/usr", "/nix/store"];

/// What a job would find at the daemon.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Files {
    /// The same as here, or nobody can tell.
    Same,
    /// The same folder, but other programs around it.
    OtherSystem,
    OtherFolder,
}

struct Mount {
    id: u64,
    parent: u64,
    /// The file system.
    device: String,
    /// What of the file system is mounted.
    root: PathBuf,
    at: PathBuf,
}

impl Mount {
    /// A line such as `36 35 98:0 /mnt1 /mnt2 rw,noatime master:1 - ext3 /dev/root rw`.
    fn parse(line: &[u8]) -> Option<Mount> {
        let mut fields = line.split(|b| *b == b' ');
        let mut text = || std::str::from_utf8(fields.next()?).ok();
        let (id, parent) = (text()?.parse().ok()?, text()?.parse().ok()?);
        let device = text()?.into();
        let mut path = || Some(PathBuf::from(unescape(fields.next()?)));
        Some(Mount {
            id,
            parent,
            device,
            root: path()?,
            at: path()?,
        })
    }
}

/// The kernel writes a space in a path as `\040`, and a few other characters in the same way.
fn unescape(path: &[u8]) -> OsString {
    let octal = |code: &[u8]| {
        let digits = code.iter().all(|b| (b'0'..=b'7').contains(b));
        let value = code.iter().fold(0, |n, b| n * 8 + u32::from(*b) - 48);
        digits.then(|| u8::try_from(value).ok())?
    };
    let mut all = vec![];
    let mut rest = path;
    while let [first, after @ ..] = rest {
        let code = after.get(..3).filter(|_| *first == b'\\');
        let byte = code.and_then(octal);
        all.push(byte.unwrap_or(*first));
        rest = &after[if byte.is_some() { 3 } else { 0 }..];
    }
    OsString::from_vec(all)
}

/// The mounts that a process sees.
struct Mounts(Vec<Mount>);

impl Mounts {
    fn parse(text: &[u8]) -> Mounts {
        Mounts(
            text.split(|b| *b == b'\n')
                .filter_map(Mount::parse)
                .collect(),
        )
    }

    /// The mount at `/`. A process whose `/` is no mount (`chroot`) sees none.
    fn first(&self) -> Option<&Mount> {
        let known: BTreeSet<u64> = self.0.iter().map(|m| m.id).collect();
        let is_first = |m: &&Mount| m.parent == m.id || !known.contains(&m.parent);
        let mut at_root = self.0.iter().filter(|m| m.at == Path::new("/"));
        at_root.find(is_first)
    }

    /// The file system that this path without links lies on, and the path in it.
    fn find(&self, path: &Path) -> Option<(&str, PathBuf)> {
        let mut mount = self.first()?;
        // As the kernel goes along the path. A mount hides what was mounted below its place before.
        for _ in &self.0 {
            let below =
                |m: &&Mount| m.parent == mount.id && m.id != mount.id && path.starts_with(&m.at);
            let on_the_way = self.0.iter().filter(below);
            match on_the_way.min_by_key(|m| m.at.components().count()) {
                Some(next) => mount = next,
                None => break,
            }
        }
        let rest = path.strip_prefix(&mount.at).ok()?;
        Some((&mount.device, mount.root.join(rest)))
    }

    /// Whether this path is the same file or folder for both. `None` if nobody can tell.
    fn agree(&self, other: &Mounts, path: &Path) -> Option<bool> {
        Some(self.find(path)? == other.find(path)?)
    }

    fn compare(&self, daemon: &Mounts, folder: &Path) -> Option<Files> {
        // No two mount namespaces share a mount.
        if self.first()?.id == daemon.first()?.id {
            return Some(Files::Same);
        }
        let mut system = SYSTEM.iter().map(|p| self.agree(daemon, Path::new(p)));
        let same_system = system.any(|same| same == Some(true));
        let same_folder = match folder == Path::new("/") {
            true => same_system,
            false => self.agree(daemon, folder)?,
        };
        Some(match (same_folder, same_system) {
            (false, _) => Files::OtherFolder,
            (true, false) => Files::OtherSystem,
            (true, true) => Files::Same,
        })
    }
}

/// What a job in `folder`, a path without links, finds at the daemon whose jobs record themselves in `dir`. One of an
/// older qrun does not say where it runs.
pub fn files(dir: &Path, folder: &Path) -> Files {
    let read = |path: &Path| Some(Mounts::parse(&fs::read(path).ok()?));
    let compare = || read(Path::new(OWN_MOUNTS))?.compare(&read(&dir.join(MOUNTS))?, folder);
    compare().unwrap_or(Files::Same)
}

/// Keep both files in `dir`, for the daemon whose jobs record themselves there. Without them all is as with an older
/// qrun, so nothing here is an error.
pub fn keep(dir: &Path) {
    if cfg!(target_os = "macos") {
        return;
    }
    if hold(dir).is_err() {
        // It would say that no job lives.
        let _ = fs::remove_file(dir.join(ALIVE));
    }
    let Ok(mut own) = File::open(OWN_MOUNTS) else {
        return;
    };
    let mut text = vec![];
    if own.read_to_end(&mut text).is_err() || write_mounts(dir, &text).is_err() {
        return;
    }
    let dir = dir.to_path_buf();
    // A disk that is mounted later would be missing for a sandbox that is made after that.
    std::thread::spawn(move || {
        while changes(&own) {
            std::thread::sleep(MOUNTS_PAUSE);
            let mut now = vec![];
            if own.rewind().is_err() || own.read_to_end(&mut now).is_err() {
                return;
            }
            if now != text {
                let _ = write_mounts(&dir, &now);
                text = now;
            }
        }
    });
}

fn private() -> OpenOptions {
    let mut new = OpenOptions::new();
    new.write(true).create(true).truncate(true).mode(0o600);
    new
}

/// Whoever reads it meanwhile finds the old one or the new one.
fn write_mounts(dir: &Path, text: &[u8]) -> io::Result<()> {
    let part = dir.join("mounts.new");
    io::Write::write_all(&mut private().open(&part)?, text)?;
    fs::rename(&part, dir.join(MOUNTS))
}

/// Wait until something was mounted or unmounted since this file was read. False if the kernel cannot tell.
fn changes(mountinfo: &File) -> bool {
    let mut poll = libc::pollfd {
        fd: mountinfo.as_raw_fd(),
        events: libc::POLLPRI,
        revents: 0,
    };
    loop {
        // SAFETY: the pointer is to a local, and it is one.
        match unsafe { libc::poll(&raw mut poll, 1, -1) } {
            -1 if io::Error::last_os_error().kind() == io::ErrorKind::Interrupted => {}
            got => return got == 1 && poll.revents & libc::POLLPRI != 0,
        }
    }
}

/// Lock `alive` for as long as this process, or one that comes from it, lives. The lock is that of the open file, which
/// all of them share.
fn hold(dir: &Path) -> io::Result<()> {
    let path = dir.join(ALIVE);
    private().open(&path)?;
    // Not to write: every job has it.
    let file = File::open(&path)?;
    file.lock_shared()?;
    let dup = |from: i32| {
        // SAFETY: no pointers. Unlike those of the standard library, the new descriptor is inherited.
        unsafe { libc::fcntl(file.as_raw_fd(), libc::F_DUPFD, from) }
    };
    // The limit on open files can be lower.
    if dup(HIGH) < 0 && dup(3) < 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

/// Whether the daemon of this directory or something that comes from it lives, in whichever PID namespace. What has
/// closed all descriptors that it did not know, as `sudo` does, is not seen. `None` if the directory does not tell.
pub fn is_held(dir: &Path) -> Option<bool> {
    let mut open = OpenOptions::new();
    // A network disk locks a file for one process only if that one may write to it.
    let file = open.read(true).write(true).open(dir.join(ALIVE)).ok()?;
    match file.try_lock() {
        Ok(()) => Some(false),
        Err(TryLockError::WouldBlock) => Some(true),
        Err(TryLockError::Error(_)) => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOST: &str = "\
29 1 254:1 / / rw - ext4 /dev/vda1 rw
30 29 0:22 / /proc rw - proc proc rw
31 29 254:2 / /home rw - ext4 /dev/vdb rw
32 29 0:30 / /tmp rw - tmpfs tmpfs rw
";

    fn compare(own: &str, daemon: &str, folder: &str) -> Option<Files> {
        let parse = |text: &str| Mounts::parse(text.as_bytes());
        parse(own).compare(&parse(daemon), Path::new(folder))
    }

    #[test]
    fn two_containers_agree_on_a_folder_only_if_it_is_the_same_volume() {
        let container = |id: u32, layer: &str, work: &str| {
            format!(
                "{id} 5 {layer} / / rw - overlay overlay rw\n\
                 {} {id} 254:1 /var/volumes/{work} /work rw - ext4 /dev/vda1 rw\n",
                id + 1
            )
        };
        let a = container(100, "0:50", "a");
        let other = |work| container(200, "0:60", work);
        let same = |folder| compare(&other("a"), &a, folder);
        assert_eq!(same("/work"), Some(Files::OtherSystem));
        assert_eq!(same("/work/deep/er"), Some(Files::OtherSystem));
        for folder in ["/", "/root", "/working"] {
            assert_eq!(same(folder), Some(Files::OtherFolder), "{folder}");
        }
        let apart = compare(&other("b"), &a, "/work");
        assert_eq!(apart, Some(Files::OtherFolder));
        // The host has the folder, but not at this path.
        assert_eq!(compare(HOST, &a, "/work"), Some(Files::OtherFolder));
        // `docker exec`.
        assert_eq!(compare(&a, &a, "/"), Some(Files::Same));
    }

    #[test]
    fn a_sandbox_with_the_files_of_the_host_agrees_with_it() {
        // bubblewrap with `--ro-bind /usr /usr --bind /home/me/a\ b /home/me/a\ b --tmpfs /tmp`.
        let sandbox = r"300 299 0:70 / / rw - tmpfs tmpfs rw
301 300 254:1 /usr /usr ro - ext4 /dev/vda1 rw
302 300 254:2 /me/a\040b /home/me/a\040b rw - ext4 /dev/vdb rw
303 300 0:71 / /tmp rw - tmpfs tmpfs rw
";
        let is = |folder| compare(sandbox, HOST, folder);
        for folder in ["/home/me/a b", "/home/me/a b/c", "/usr/share", "/"] {
            assert_eq!(is(folder), Some(Files::Same), "{folder}");
        }
        for folder in ["/tmp/x", "/home/me"] {
            assert_eq!(is(folder), Some(Files::OtherFolder), "{folder}");
        }
        // `--bind / /`, and a service with a `/tmp` of its own.
        let service = HOST.replace("0:30 / /tmp", "254:1 /tmp/private /tmp");
        let service = service.replace("29 1 ", "400 1 ").replace(" 29 ", " 400 ");
        let is = |folder| compare(&service, HOST, folder);
        assert_eq!(is("/home/me"), Some(Files::Same));
        assert_eq!(is("/srv"), Some(Files::Same));
        assert_eq!(is("/tmp/x"), Some(Files::OtherFolder));
    }

    #[test]
    fn a_mount_hides_what_was_mounted_below_it() {
        // `/a/b` first, then `/a` over it, then a second one over that.
        let hidden = "\
1 0 8:1 / / rw - ext4 a rw
2 1 8:2 / /a/b rw - ext4 b rw
3 1 8:3 / /a rw - ext4 c rw
4 3 8:4 /x /a rw - ext4 d rw
";
        let mounts = Mounts::parse(hidden.as_bytes());
        let found = mounts.find(Path::new("/a/b/c")).unwrap();
        assert_eq!(found, ("8:4", "/x/b/c".into()));
        assert_eq!(mounts.find(Path::new("/ab")), Some(("8:1", "/ab".into())));
    }

    #[test]
    fn what_cannot_be_read_changes_nothing() {
        // `chroot` into a folder that is no mount.
        let chroot = "30 29 0:22 / /proc rw - proc proc rw\n";
        assert_eq!(compare(chroot, HOST, "/home"), None);
        assert_eq!(compare(HOST, "", "/home"), None);
        assert_eq!(
            files(Path::new("/nonexistent"), Path::new("/")),
            Files::Same
        );
        assert_eq!(unescape(br"/a\0"), OsString::from(r"/a\0"));
        assert_eq!(unescape(br"/a\134\011b"), OsString::from("/a\\\tb"));
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn a_directory_tells_whether_something_of_its_daemon_lives() {
        let dir = std::env::temp_dir().join(format!("qrun-unit-alive-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let unmarked = is_held(&dir);
        fs::write(dir.join(ALIVE), "").unwrap();
        let free = is_held(&dir);
        // Until this process ends, and the other programs that the tests start meanwhile.
        hold(&dir).unwrap();
        let held = is_held(&dir);
        let _ = fs::remove_dir_all(&dir);
        assert_eq!((unmarked, free, held), (None, Some(false), Some(true)));
    }
}
