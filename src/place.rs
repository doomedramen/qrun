//! Where a daemon runs, for commands and daemons elsewhere: containers and sandboxes can share a `QRUN_HOME`, and with it
//! a queue. A job runs with the files and the process ids of its daemon, and neither has to be those of the command
//! ([decision](../docs/decisions/2026-12-30-containers-share-a-queue-only-with-the-same-folder.md)).
//!
//! A daemon on Linux keeps this next to the records of its jobs (`jobs`):
//!
//! - `place`: its mount namespace and its `/`. A command with the same ones sees the same files.
//! - `folder`: a pipe by which any other command asks which folder the daemon finds at a path (`serve`).
//! - `locks`, which is empty: the daemon locks the output file of every job as it starts, by the descriptor that pueue has
//!   given the job. The lock is that of the open file, so all of the job have it that still have its stdout or stderr. It
//!   counts in every PID namespace of the machine, and ends with the last of them.
//!
//! So a job is queued only for a folder that the daemon has too. The next daemon can run elsewhere. Then the job brings along
//! what its folder is known by (`Folder`).
//!
//! macOS has neither containers nor PID namespaces, and none of this.
use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::ffi::{CString, OsString};
use std::fs::{self, OpenOptions, TryLockError};
use std::io::{self, Read, Write};
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

/// The variable of a job that holds its `Folder`.
pub const VARIABLE: &str = "QRUN_FOLDER";
const PLACE: &str = "place";
const FOLDER: &str = "folder";
const LOCKS: &str = "locks";
/// Where pueue keeps the output of its tasks, in the daemon's directory.
const OUTPUTS: &str = "task_logs";
/// How long to wait for the daemon to say what it finds. It only looks, but a disk can be slow.
const ANSWER_LIMIT: Duration = Duration::from_secs(5);
const POLL: Duration = Duration::from_millis(5);
/// Where the programs of a system are. A sandbox makes a `/` of its own, but shows these.
const SYSTEM: [&str; 3] = ["/", "/usr", "/nix/store"];

/// What a job would find at the daemon.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Files {
    /// The same as here, or the daemon is one of an older qrun, which does not tell.
    Same,
    /// The same folder, but other programs around it.
    OtherSystem,
    OtherFolder,
}

/// Device and inode of a folder. They tell it from every other one only while both are there: a container that is started
/// again gets the numbers that another one had.
type Inode = Option<(u64, u64)>;

fn inode(path: &Path) -> Inode {
    fs::metadata(path).ok().map(|m| (m.dev(), m.ino()))
}

/// The folder and the system around it, as this process finds them.
fn look(folder: &Path) -> Vec<Inode> {
    let paths = [folder].into_iter().chain(SYSTEM.map(Path::new));
    paths.map(inode).collect()
}

fn compare(folder: &Path, here: &[Inode], there: &[Inode]) -> Files {
    let same = |i: usize| here[i].is_some() && there.get(i) == Some(&here[i]);
    let same_system = (1..here.len()).any(same);
    // Every sandbox makes a `/` of its own.
    let same_folder = same(0) || folder == Path::new("/") && same_system;
    match (same_folder, same_system) {
        (false, _) => Files::OtherFolder,
        (true, false) => Files::OtherSystem,
        (true, true) => Files::Same,
    }
}

/// The mount namespace and the `/` of this process. No two that live have the same number.
fn place() -> Option<String> {
    let space = fs::read_link("/proc/self/ns/mnt").ok()?;
    let (device, number) = inode(Path::new("/"))?;
    Some(format!("{} {device}:{number}", space.display()))
}

/// What a job in `folder`, a path without links, finds at the live daemon whose jobs record themselves in `dir`.
pub fn files(dir: &Path, folder: &Path) -> io::Result<Files> {
    if !dir.join(FOLDER).exists() {
        return Ok(Files::Same);
    }
    let there = fs::read_to_string(dir.join(PLACE)).ok();
    if there.is_some() && there == place() {
        return Ok(Files::Same);
    }
    let answer = ask(dir, FOLDER, folder.as_os_str().as_bytes(), ANSWER_LIMIT)?;
    let there: Vec<Inode> = (answer.lines())
        .map(|line| {
            let (device, number) = line.split_once(' ')?;
            Some((device.parse().ok()?, number.parse().ok()?))
        })
        .collect();
    Ok(compare(folder, &look(folder), &there))
}

/// Say where this daemon runs. `dir` is where its jobs record themselves. Without it all is as with an older qrun, so
/// nothing here is an error.
pub fn keep(dir: &Path) {
    if cfg!(target_os = "macos") {
        return;
    }
    let _ = private().open(dir.join(LOCKS));
    let place = place().unwrap_or_default();
    let _ = private()
        .open(dir.join(PLACE))
        .and_then(|mut file| file.write_all(place.as_bytes()));
    let _ = serve(dir, FOLDER, |_, asked| {
        let found = look(Path::new(&OsString::from_vec(asked)));
        let line = |i: Inode| i.map_or("-\n".into(), |(d, n)| format!("{d} {n}\n"));
        found.into_iter().map(line).collect()
    });
}

fn private() -> OpenOptions {
    let mut new = OpenOptions::new();
    new.write(true).create(true).truncate(true).mode(0o600);
    new
}

/// Answer what commands elsewhere ask this daemon. A request is a file `NAME.ID` in `dir` and a byte into the pipe `NAME`.
/// `answer` gets the ID and the content. Its text goes into the file `answer.NAME.ID`, and then the request is removed.
pub fn serve(
    dir: &Path,
    name: &'static str,
    answer: impl Fn(&str, Vec<u8>) -> String + Send + 'static,
) -> io::Result<()> {
    let path = dir.join(name);
    let c_path = CString::new(path.as_os_str().as_bytes())?;
    // SAFETY: the pointer is to a text that ends with a zero and lives until after the call.
    if unsafe { libc::mkfifo(c_path.as_ptr(), 0o600) } != 0 {
        return Err(io::Error::last_os_error());
    }
    // Also to write, so that it never ends.
    let opened = OpenOptions::new().read(true).write(true).open(&path);
    let mut pipe = opened.inspect_err(|_| {
        let _ = fs::remove_file(&path);
    })?;
    let dir = dir.to_path_buf();
    std::thread::spawn(move || {
        while pipe.read(&mut [0; 64]).is_ok() {
            for entry in fs::read_dir(&dir).into_iter().flatten().flatten() {
                let file = entry.file_name();
                let id = file.to_str().and_then(|n| n.strip_prefix(name));
                let Some(id) = id.and_then(|n| n.strip_prefix('.')) else {
                    continue;
                };
                let text = answer(id, fs::read(entry.path()).unwrap_or_default());
                let _ = private()
                    .open(dir.join(format!("answer.{name}.{id}")))
                    .and_then(|mut file| file.write_all(text.as_bytes()));
                let _ = fs::remove_file(entry.path());
            }
        }
    });
    Ok(())
}

/// Ask the daemon whose jobs record themselves in `dir`, under an ID that nobody else uses.
fn ask(dir: &Path, name: &str, text: &[u8], limit: Duration) -> io::Result<String> {
    let now = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH);
    let id = format!(
        "{}-{}",
        std::process::id(),
        now.unwrap_or_default().as_nanos()
    );
    ask_as(dir, name, &id, text, limit)
}

pub fn ask_as(
    dir: &Path,
    name: &str,
    id: &str,
    text: &[u8],
    limit: Duration,
) -> io::Result<String> {
    let request = dir.join(format!("{name}.{id}"));
    let part = dir.join(format!("new.{name}.{id}"));
    let answer = dir.join(format!("answer.{name}.{id}"));
    let deadline = Instant::now() + limit;
    let wait = || {
        // Another request can have the daemon look at any time.
        private().open(&part)?.write_all(text)?;
        fs::rename(&part, &request)?;
        let mut pipe = OpenOptions::new();
        // Without a daemon nobody would ever read it.
        pipe.write(true).custom_flags(libc::O_NONBLOCK);
        pipe.open(dir.join(name))?.write_all(b"\n")?;
        while request.exists() {
            if Instant::now() > deadline {
                return Err(io::ErrorKind::TimedOut.into());
            }
            std::thread::sleep(POLL);
        }
        fs::read_to_string(&answer)
    };
    let answered = wait();
    for file in [&part, &request, &answer] {
        let _ = fs::remove_file(file);
    }
    answered
}

struct Mount {
    id: u64,
    parent: u64,
    device: String,
    /// What of the file system is mounted.
    root: PathBuf,
    at: PathBuf,
    kind: String,
    source: String,
    options: String,
}

impl Mount {
    /// A line such as `36 35 98:0 /mnt1 /mnt2 rw,noatime master:1 - ext3 /dev/root rw`.
    fn parse(line: &[u8]) -> Option<Mount> {
        let fields: Vec<&[u8]> = line.split(|b| *b == b' ').collect();
        let text = |i: usize| Some(String::from_utf8_lossy(fields.get(i)?).into_owned());
        let path = |i: usize| Some(PathBuf::from(unescape(fields.get(i)?)));
        // There is any number of fields before it.
        let dash = 6 + fields.get(6..)?.iter().position(|f| *f == b"-")?;
        Some(Mount {
            id: text(0)?.parse().ok()?,
            parent: text(1)?.parse().ok()?,
            device: text(2)?,
            root: path(3)?,
            at: path(4)?,
            kind: text(dash + 1)?,
            source: text(dash + 2)?,
            options: text(dash + 3).unwrap_or_default(),
        })
    }

    /// Where a container keeps what it writes into its own `/`. It stays the same when the container is started again, and
    /// no other one has it.
    fn layer(&self) -> Option<&str> {
        let mut options = self.options.split(',');
        let layer = options.find_map(|o| o.strip_prefix("upperdir="));
        layer.filter(|_| self.kind == "overlay")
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
        let lines = text.split(|b| *b == b'\n');
        Mounts(lines.filter_map(Mount::parse).collect())
    }

    /// The mount at `/`. A process whose `/` is no mount (`chroot`) sees none.
    fn first(&self) -> Option<&Mount> {
        let known: BTreeSet<u64> = self.0.iter().map(|m| m.id).collect();
        let is_first = |m: &&Mount| m.parent == m.id || !known.contains(&m.parent);
        let mut at_root = self.0.iter().filter(|m| m.at == Path::new("/"));
        at_root.find(is_first)
    }

    /// The mount that this path without links lies on, and the path in its file system.
    fn find(&self, path: &Path) -> Option<(&Mount, PathBuf)> {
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
        // Without the `/` that `join` puts after the root itself.
        Some((mount, mount.root.join(rest).components().collect()))
    }
}

/// What a folder is known by also after its container or the machine was started again. What cannot be found out is `None`.
#[derive(Clone, Debug, Default, PartialEq)]
struct Folder {
    /// The one that this process runs in, if its `/` says so: `Mount::layer`, or else a name that ends with it.
    container: Option<String>,
    /// The start of the machine.
    boot: Option<String>,
    disk: Option<Disk>,
    /// The path in the file system. A folder that was made anew there is the same one, as for every queued job.
    path: Option<String>,
    /// The inode and the time when the folder was made. It keeps both if it, or its disk, gets another name. But a copy of
    /// the whole file system has them too.
    made: Option<String>,
}

/// The file system that a folder lies on.
#[derive(Clone, Debug, PartialEq)]
struct Disk {
    kind: String,
    /// `Mount::layer`, a disk, a folder of another machine, or any word.
    source: String,
    /// The number of the device. Another file system can get it later, at the latest after the next start of the machine.
    device: String,
    /// For a source that is any word: when the folder was made that is mounted.
    since: String,
}

/// File systems without snapshots. A snapshot is a copy in which each folder has the inode and the time of the first one.
const NO_SNAPSHOTS: [&str; 6] = ["ext2", "ext3", "ext4", "xfs", "f2fs", "tmpfs"];

impl Disk {
    /// Its folders end with the mount, and are never those of another container.
    fn is_private(&self) -> bool {
        let in_memory = ["tmpfs", "ramfs"].contains(&self.kind.as_str());
        in_memory || self.kind.contains("overlay") && !self.source.contains('/')
    }

    /// The system can give such a disk another name whenever it starts.
    fn is_numbered(&self) -> bool {
        self.source.starts_with("/dev/")
    }
}

/// In nanoseconds since 1970.
fn made(meta: &fs::Metadata) -> Option<u128> {
    let since = meta.created().ok()?.duration_since(SystemTime::UNIX_EPOCH);
    Some(since.ok()?.as_nanos())
}

impl Folder {
    /// As this process finds it.
    fn at(path: &Path) -> Folder {
        let mounts = fs::read("/proc/self/mountinfo").unwrap_or_default();
        let meta = |path: &Path| fs::metadata(path).ok();
        let made_at = |at: &Path| made(&meta(at)?);
        let boot = fs::read_to_string("/proc/sys/kernel/random/boot_id").unwrap_or_default();
        let inode = meta(path).and_then(|m| Some(format!("{} {}", m.ino(), made(&m)?)));
        Folder::new(&Mounts::parse(&mounts), path, made_at, boot.trim(), inode)
    }

    fn new(
        mounts: &Mounts,
        path: &Path,
        made_at: impl Fn(&Path) -> Option<u128>,
        boot: &str,
        made: Option<String>,
    ) -> Folder {
        let disk = |mount: &Mount| {
            let source = mount.layer().unwrap_or(&mount.source).to_string();
            let since = (!source.contains('/')).then(|| made_at(&mount.at).unwrap_or_default());
            Disk {
                kind: mount.kind.clone(),
                device: mount.device.clone(),
                since: since.map_or(String::new(), |s| s.to_string()),
                source,
            }
        };
        let container = mounts.first().and_then(|first| {
            let layer = first.layer().map(str::to_string);
            // `fuse-overlayfs` does not say which layer it is.
            let nameless = || {
                let d = disk(first);
                let name = format!("{} {} {boot}", d.device, d.since);
                d.kind.contains("overlay").then_some(name)
            };
            layer.or_else(nameless)
        });
        let found = mounts.find(path);
        Folder {
            container,
            boot: (!boot.is_empty()).then(|| boot.into()),
            // Containers of one image share the inodes of what they have not changed.
            made: made.filter(|_| {
                found
                    .as_ref()
                    .is_none_or(|(m, _)| !m.kind.contains("overlay"))
            }),
            disk: found.as_ref().map(|(mount, _)| disk(mount)),
            path: found.map(|(_, inside)| inside.display().to_string()),
        }
    }

    /// Whether they count as two folders. In doubt they do, and the job is given up. Only a machine that was started again
    /// and shows no container keeps its jobs then.
    fn is_other(&self, other: &Folder) -> bool {
        let same = |a: &Option<String>, b: &Option<String>| a.is_some() && a == b;
        let (Some(a), Some(b)) = (&self.disk, &other.disk) else {
            return false;
        };
        if same(&self.container, &other.container) {
            return false;
        }
        let no_container = self.container.is_none() && other.container.is_none();
        // Not known is not another one: only then does a machine keep a job in doubt.
        let same_boot = self.boot.is_none() || other.boot.is_none() || self.boot == other.boot;
        let same_path = self.path == other.path;
        let same_source = a.source == b.source;
        let is_private = a.is_private() || b.is_private();

        let same_place = if same_boot {
            let same_mount =
                a.source.contains('/') || (&a.device, &a.since) == (&b.device, &b.since);
            same_source && same_path && same_mount
        } else if is_private {
            // Nothing is left of it. On one machine the path is all that such a folder ever had.
            no_container
        } else {
            same_source && same_path
        };
        // A copy has another path in the same file system, or lies on another disk.
        let same_disk = if same_boot {
            a.device == b.device
        } else {
            !is_private && (same_source || no_container && a.is_numbered() && b.is_numbered())
        };
        let no_copy = same_path || NO_SNAPSHOTS.contains(&a.kind.as_str());
        let same_made = match (&self.made, &other.made) {
            (Some(a), Some(b)) => a == b,
            // Not every file system knows the time.
            _ => same_path && no_container && !same_boot,
        };
        !same_place && !(same_made && same_disk && no_copy)
    }

    /// `path` is the one that the job knows it by.
    fn to_json(&self, path: &str) -> Value {
        let disk = self.disk.as_ref();
        let disk = disk.map(|d| [&d.kind, &d.source, &d.device, &d.since]);
        json!([path, self.container, self.boot, disk, self.path, self.made])
    }

    fn from_json(all: &Value) -> Folder {
        let text = |v: &Value| Some(v.as_str()?.to_string());
        let disk = |v: &Value| {
            Some(Disk {
                kind: text(&v[0])?,
                source: text(&v[1])?,
                device: text(&v[2])?,
                since: text(&v[3])?,
            })
        };
        Folder {
            container: text(&all[1]),
            boot: text(&all[2]),
            disk: disk(&all[3]),
            path: text(&all[4]),
            made: text(&all[5]),
        }
    }
}

/// The variable for a job in `folder`, a path without links. Called where the job is queued, once `files` has shown that the
/// daemon has the same one. The path is in it because an older qrun hands it on from a job to what that job queues.
pub fn variable(folder: &str) -> Option<(String, String)> {
    if cfg!(target_os = "macos") {
        return None;
    }
    let value = Folder::at(Path::new(folder)).to_json(folder);
    Some((VARIABLE.into(), value.to_string()))
}

/// Whether the job in `folder` with this variable was queued for another folder than the one that is here
/// (`Folder::is_other`).
pub fn is_other(folder: &Path, variable: &str) -> bool {
    let Ok(all) = serde_json::from_str::<Value>(variable) else {
        return false;
    };
    all[0].as_str().is_some_and(|path| Path::new(path) == folder)
        // Without it the job cannot start anyway, and the reason says so.
        && folder.exists()
        && Folder::at(folder).is_other(&Folder::from_json(&all))
}

/// Lock the output of the job that has just started. pueue calls this, by its log, while it still has the file open
/// itself. `dir` is where the jobs of this daemon record themselves.
pub fn lock_output(dir: &Path) {
    if cfg!(target_os = "macos") || !dir.join(LOCKS).exists() {
        return;
    }
    if !matches!(lock_open_outputs(), Ok(true)) {
        // It would say that this job is gone.
        let _ = fs::remove_file(dir.join(LOCKS));
    }
}

/// False if there is none.
fn lock_open_outputs() -> io::Result<bool> {
    let mut found = false;
    for entry in fs::read_dir("/proc/self/fd")?.flatten() {
        let number = entry.file_name().to_str().and_then(|n| n.parse().ok());
        // Another thread can have closed it by now.
        let (Some(number), Ok(path)) = (number, fs::read_link(entry.path())) else {
            continue;
        };
        if !is_output(&path) {
            continue;
        }
        // SAFETY: no pointers. If the number belongs to another file by now, that one is locked until it is closed, and
        // nobody but `is_held` asks for a lock that this one is in the way of.
        if unsafe { libc::flock(number, libc::LOCK_SH | libc::LOCK_NB) } != 0 {
            return Err(io::Error::last_os_error());
        }
        found = true;
    }
    Ok(found)
}

fn is_output(path: &Path) -> bool {
    let folder = path.parent().and_then(Path::file_name);
    folder.is_some_and(|f| f == OUTPUTS) && path.extension().is_some_and(|e| e == "log")
}

/// Whether something of a job lives that this daemon, or one before it, had started, in whichever PID namespace. What has
/// neither the stdout nor the stderr of the job any more is not seen. `None` if the daemon did not lock them. `dir` is
/// where its jobs recorded themselves.
pub fn is_held(dir: &Path) -> Option<bool> {
    dir.join(LOCKS).symlink_metadata().ok()?;
    let outputs = dir.parent()?.parent()?.join(OUTPUTS);
    let mut held = false;
    for entry in fs::read_dir(outputs).ok()?.flatten() {
        let path = entry.path();
        if !is_output(&path) {
            continue;
        }
        // pueue removes the output of a task that was collected.
        let Ok(file) = OpenOptions::new().read(true).write(true).open(path) else {
            continue;
        };
        held |= matches!(file.try_lock(), Err(TryLockError::WouldBlock));
    }
    Some(held)
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOST: &str = "\
29 1 254:1 / / rw - ext4 /dev/vda1 rw
30 29 0:22 / /proc rw - proc proc rw
31 29 254:2 / /home rw - ext4 /dev/vdb rw
32 29 0:30 / /tmp rw shared:7 master:1 - tmpfs tmpfs rw
";

    /// The folder in these mounts, all of which were made at `at_made`.
    fn folder_in(
        mounts: &str,
        path: &str,
        at_made: u128,
        boot: &str,
        made: Option<&str>,
    ) -> Folder {
        let mounts = Mounts::parse(mounts.as_bytes());
        let made = made.map(str::to_string);
        Folder::new(&mounts, Path::new(path), |_| Some(at_made), boot, made)
    }

    fn container(layer: &str, volume: &str) -> String {
        format!(
            "861 630 0:138 / / rw - overlay overlay rw,lowerdir=/l/7:/l/3,upperdir=/l/{layer}/fs,workdir=/l/w\n\
             870 861 254:1 /volumes/{volume} /work rw master:3 - ext4 /dev/vda1 rw\n\
             871 861 0:146 / /mem rw - tmpfs none rw\n\
             872 861 0:38 /Users/{volume} /mac rw - virtiofs mac rw\n"
        )
    }

    /// The numbers of the first container are free for the second one, and it gets them.
    #[test]
    fn a_folder_of_another_container_is_known_although_its_numbers_are_the_same() {
        let of = |layer, volume, path, at_made| {
            let made = (path == "/app").then_some("5 100");
            folder_in(&container(layer, volume), path, at_made, "boot", made)
        };
        for (path, is_other) in [
            ("/work", false),
            ("/work/deep/er", false),
            ("/app", true),
            ("/mem/x", true),
            ("/mac", false),
        ] {
            let (a, c) = (of("1", "v", path, 1), of("2", "v", path, 2));
            // `made_at` is that of the folder itself there, which both have.
            let c = if path == "/mac" {
                of("2", "v", path, 1)
            } else {
                c
            };
            assert_eq!(c.is_other(&a), is_other, "{path}");
        }
        for path in ["/work", "/mac"] {
            assert!(
                of("2", "w", path, 1).is_other(&of("1", "v", path, 1)),
                "{path}"
            );
        }
    }

    #[test]
    fn a_container_that_was_started_again_has_the_same_folders() {
        let before = container("1", "v");
        let after = before.replace("0:138", "0:140").replace("0:146", "0:150");
        for path in ["/", "/app", "/work", "/mem/x", "/mac"] {
            let was = folder_in(&before, path, 1, "boot", None);
            // The folder can have been made anew meanwhile.
            let is = folder_in(&after, path, 2, "boot", Some("9 9"));
            assert!(!is.is_other(&was), "{path}");
        }
    }

    #[test]
    fn a_machine_that_was_started_again_has_the_same_folders() {
        let after = HOST.replace("0:30", "0:33");
        for path in ["/", "/srv/x", "/home/me", "/tmp/x"] {
            let was = folder_in(HOST, path, 1, "one", Some("5 100"));
            assert!(
                !folder_in(&after, path, 2, "two", None).is_other(&was),
                "{path}"
            );
        }
        // The disks can have changed their names.
        let after = after.replace("254:2", "254:9").replace("vdb", "vdc");
        let home = |mounts, boot, made| folder_in(mounts, "/home/me", 1, boot, made);
        let was = home(HOST, "one", Some("5 100"));
        for (made, is_other) in [(Some("5 100"), false), (None, false), (Some("5 200"), true)] {
            assert_eq!(
                home(&after, "two", made).is_other(&was),
                is_other,
                "{made:?}"
            );
        }
    }

    /// Each line is two folders with the same inode and time: the layer of the container, and the source, device and path of
    /// what is mounted at `/work`. Then whether they are one folder in the same boot, and after the next start.
    const COPIES: &str = "
btrfs     1 /dev/vdb       0:40  /p1  2 /dev/vdb       0:40  /p2  other other
btrfs     1 /dev/vdb       0:40  /p1  1 /dev/vdb       0:40  /p2  one   one
btrfs     1 /dev/vdb       0:40  /p   2 /dev/vdb       0:40  /p   one   one
btrfs     - /dev/vdb       0:40  /p1  - /dev/vdb       0:40  /p2  other other
btrfs     - /dev/sdb       0:40  /p   - /dev/sdc       0:44  /p   other one
btrfs     - /dev/sdb       0:40  /p1  - /dev/sdc       0:44  /p2  other other
ext4      - /dev/sdb       8:16  /p   - /dev/sdc       8:32  /p   other one
ext4      1 /dev/sdb       8:16  /p   2 /dev/sdc       8:32  /p   other other
ext4      1 /dev/mapper/p1 253:1 /    2 /dev/mapper/p2 253:2 /    other other
ext4      1 /dev/vda1      254:1 /p   2 /dev/vda1      254:1 /q   one   one
xfs       1 /dev/vda1      254:1 /p   2 /dev/vda1      254:1 /q   one   one
zfs       1 tank/p1        0:41  /    2 tank/p2        0:42  /    other other
zfs       - tank/p1        0:41  /    - tank/p2        0:42  /    other other
tmpfs     1 none           0:50  /    2 none           0:51  /    other other
tmpfs     - none           0:50  /    - none           0:51  /    other one
tmpfs     1 none           0:50  /p   2 none           0:50  /q   one   other
virtiofs  1 mac            0:38  /a   2 mac            0:38  /b   other other
virtiofs  1 mac            0:38  /a   2 mac            0:38  /a   one   one
fuse-overlayfs - fuse-overlayfs 0:60 / - fuse-overlayfs 0:61 /    other other
fuse-overlayfs - fuse-overlayfs 0:60 / - fuse-overlayfs 0:60 /    one   other
";

    #[test]
    fn an_inode_and_its_time_prove_nothing_where_a_copy_can_have_them() {
        let of = |kind: &str, side: &[&str], boot| {
            let [layer, source, device, root] = side else {
                panic!("{side:?}")
            };
            let mounted = |at| format!("{device} {root} {at} rw - {kind} {source} rw");
            let mounts = match (kind, *layer) {
                // It is the `/` of the container.
                ("fuse-overlayfs", _) => format!("1 0 {}", mounted("/")),
                (_, "-") => format!("{HOST}40 29 {}", mounted("/work")),
                _ => format!(
                    "{}2 861 {}",
                    container(layer, "v").replace("/work", "/v"),
                    mounted("/work")
                ),
            };
            folder_in(&mounts, "/work", 1, boot, Some("5 100"))
        };
        for line in COPIES.trim().lines() {
            let all: Vec<&str> = line.split_whitespace().collect();
            for (boot, expected) in [("one", all[9]), ("two", all[10])] {
                let was = of(all[0], &all[1..5], "one");
                let is = of(all[0], &all[5..9], boot);
                assert_eq!(is.is_other(&was), expected == "other", "{boot}: {line}");
                assert_eq!(was.is_other(&is), expected == "other", "{boot}: {line}");
            }
        }
    }

    #[test]
    fn another_path_on_another_disk_is_another_folder_if_the_time_is_not_known() {
        let on = |disk: &str, root, boot| {
            let mounts = format!("{HOST}40 29 {disk} rw\n").replace("ROOT", root);
            folder_in(&mounts, "/work", 1, boot, None)
        };
        let was = on("8:16 ROOT /work rw - ext4 /dev/sdb", "/p", "one");
        let is = |root| on("8:32 ROOT /work rw - ext4 /dev/sdc", root, "two").is_other(&was);
        assert!(!is("/p"));
        assert!(is("/q"));
    }

    #[test]
    fn a_sandbox_shares_with_the_host_what_it_shows_of_it() {
        // bubblewrap with `--ro-bind /usr /usr --bind /home/me/a\ b /home/me/a\ b --tmpfs /tmp`.
        let sandbox = r"300 299 0:70 / / rw - tmpfs tmpfs rw
301 300 254:1 /usr /usr ro - ext4 /dev/vda1 rw
302 300 254:2 /me/a\040b /home/me/a\040b rw - ext4 /dev/vdb rw
303 300 0:71 / /tmp rw - tmpfs tmpfs rw
";
        let is_other = |path| {
            let host = folder_in(HOST, path, 1, "boot", None);
            folder_in(sandbox, path, 2, "boot", None).is_other(&host)
        };
        for path in ["/home/me/a b", "/home/me/a b/c", "/usr/share"] {
            assert!(!is_other(path), "{path}");
        }
        for path in ["/tmp/x", "/home/me"] {
            assert!(is_other(path), "{path}");
        }
        // It shows one folder of the `/tmp` outside.
        let sandbox = format!("{sandbox}304 303 0:30 /p /tmp/p rw - tmpfs tmpfs rw\n");
        let p = |mounts, at_made| folder_in(mounts, "/tmp/p", at_made, "boot", Some("7 70"));
        assert!(!p(&sandbox, 2).is_other(&p(HOST, 1)));
    }

    #[test]
    fn a_job_sees_the_folder_and_the_system_of_its_daemon() {
        let at = |i| Some((1, i));
        let host = [at(9), at(2), at(3), None];
        let is = |folder: &str, here: &[Inode]| compare(Path::new(folder), here, &host);
        assert_eq!(is("/work", &host), Files::Same);
        // A sandbox with the `/usr` of the host.
        assert_eq!(is("/work", &[at(9), at(7), at(3), None]), Files::Same);
        assert_eq!(is("/", &[at(7), at(7), at(3), None]), Files::Same);
        assert_eq!(
            is("/work", &[at(9), at(7), at(8), None]),
            Files::OtherSystem
        );
        assert_eq!(
            is("/work", &[at(8), at(2), at(3), None]),
            Files::OtherFolder
        );
        // Two that are missing are not the same.
        assert_eq!(is("/", &[at(7), at(7), None, None]), Files::OtherFolder);
        assert_eq!(compare(Path::new("/x"), &host, &[]), Files::OtherFolder);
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
        let find = |path| {
            let (mount, inside) = mounts.find(Path::new(path)).unwrap();
            (mount.source.as_str(), inside)
        };
        assert_eq!(find("/a/b/c"), ("d", "/x/b/c".into()));
        assert_eq!(find("/ab"), ("a", "/ab".into()));
    }

    #[test]
    fn what_cannot_be_read_changes_nothing() {
        let host = folder_in(HOST, "/home", 1, "boot", None);
        // `chroot` into a folder that is no mount.
        let chroot = "30 29 0:22 / /proc rw - proc proc rw\n";
        for mounts in [chroot, "", "1 0 8:1\n"] {
            let unknown = folder_in(mounts, "/home", 1, "boot", None);
            assert!(!unknown.is_other(&host) && !host.is_other(&unknown));
        }
        let files = files(Path::new("/nonexistent"), Path::new("/"));
        assert_eq!(files.unwrap(), Files::Same);
        for variable in [
            "",
            "{}",
            "[]",
            r#"["/tmp"]"#,
            r#"["/usr", null, null, ["ext4", "/dev/x", "8:1", ""], "/", null]"#,
            r#"["/tmp", null, null, ["ext4"], "/", null]"#,
        ] {
            assert!(!is_other(Path::new("/tmp"), variable), "{variable}");
        }
        assert_eq!(unescape(br"/a\0"), OsString::from(r"/a\0"));
        assert_eq!(unescape(br"/a\134\011b"), OsString::from("/a\\\tb"));
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn a_job_brings_its_folder_along() {
        let dir = std::env::temp_dir().canonicalize().unwrap();
        let (_, own) = variable(dir.to_str().unwrap()).unwrap();
        assert!(!is_other(&dir, &own));
        let mut parts: Vec<Value> = serde_json::from_str(&own).unwrap();
        parts[1..].fill(Value::Null);
        parts[3] = json!(["btrfs", "/dev/x", "0:1", ""]);
        parts[4] = json!("/volumes/x");
        let other = Value::from(parts).to_string();
        assert!(is_other(&dir, &other), "{own}");
        // Handed on by a job in another folder.
        assert!(!is_other(Path::new("/usr"), &other));
    }

    #[test]
    fn a_daemon_answers_who_asks_it() {
        let dir = std::env::temp_dir().join(format!("qrun-unit-ask-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let limit = Duration::from_secs(20);
        let nobody = ask(&dir, "x", b"a", limit);
        serve(&dir, "x", |id, text| format!("{id} {}", text.len())).unwrap();
        let answer = ask_as(&dir, "x", "7", b"abc", limit);
        let left = fs::read_dir(&dir).unwrap().count();
        let _ = fs::remove_dir_all(&dir);
        assert!(nobody.is_err());
        assert_eq!(answer.unwrap(), "7 3");
        // The pipe itself.
        assert_eq!(left, 1);
    }

    #[test]
    fn a_lock_on_an_output_says_that_something_of_a_job_lives() {
        let base = std::env::temp_dir().join(format!("qrun-unit-locks-{}", std::process::id()));
        let dir = base.join("jobs/x");
        fs::create_dir_all(&dir).unwrap();
        fs::create_dir(base.join(OUTPUTS)).unwrap();
        let output = fs::File::create(base.join(OUTPUTS).join("0.log")).unwrap();
        let of_older_qrun = is_held(&dir);
        fs::write(dir.join(LOCKS), "").unwrap();
        let free = is_held(&dir);
        output.lock_shared().unwrap();
        let held = is_held(&dir);
        let _ = fs::remove_dir_all(&base);
        assert_eq!((of_older_qrun, free, held), (None, Some(false), Some(true)));
    }
}
