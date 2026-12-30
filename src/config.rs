//! Group limits from `~/.config/qrun/config.toml`:
//!
//! ```toml
//! [groups]
//! gpu = 1
//! cpu = 2
//! ```
use crate::fmt::{cell, one_line, COMMAND_WIDTH};
use crate::lost;
use std::collections::BTreeMap;
use std::ffi::{CStr, CString, OsStr, OsString};
use std::io::{self, ErrorKind, Read};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{mpsc, OnceLock};
use std::time::{Duration, Instant};

pub const DEFAULT_GROUP: &str = "heavy";
/// How long the static build waits for the user database, which can be a server that is gone. Below
/// `START_LIMIT` in `daemon`, because a daemon that starts may have to look it up again.
const LOOKUP_LIMIT: Duration = Duration::from_secs(5);
/// Where `getent` is on most systems, and on NixOS. Not looked for in `PATH`: with that of another caller
/// it could be another program with another answer, and so a second queue.
const GETENT: [&str; 2] = ["/usr/bin/getent", "/run/current-system/sw/bin/getent"];

/// An environment variable of qrun. An empty one counts as not set.
fn variable(name: &str) -> Option<OsString> {
    std::env::var_os(name).filter(|v| !v.is_empty())
}

/// Whether Gemini CLI has started this command. It sets the variable to this value for each one.
pub fn gemini_cli() -> bool {
    std::env::var_os("GEMINI_CLI").is_some_and(|v| v == "1")
}

/// The group to queue in: the one that was given, else `QRUN_GROUP`, else the default.
pub fn group(given: Option<String>) -> Result<String, String> {
    match given {
        Some(g) if g.is_empty() => Err("qrun: -g needs the name of a group".to_string()),
        Some(g) => Ok(g),
        None => match variable("QRUN_GROUP") {
            None => Ok(DEFAULT_GROUP.to_string()),
            Some(g) => g
                .into_string()
                .map_err(|_| "qrun: QRUN_GROUP is not UTF-8".to_string()),
        },
    }
}

#[derive(Debug, Default, PartialEq)]
pub struct Config {
    pub groups: BTreeMap<String, u32>,
}

/// A config error as one line. TOML's reasons and quoted group names can hold line breaks.
fn bad_config(reason: &str) -> String {
    format!("qrun: bad config: {}", one_line(reason))
}

fn syntax_error(text: &str, e: &toml::de::Error) -> String {
    // The parser gives no message for some errors, such as a file that ends after `gpu =`.
    let reason = match e.message().trim() {
        "" => "not valid TOML",
        m => m,
    };
    match e.span().and_then(|s| text.get(..s.start)) {
        Some(before) => {
            let line = before.matches('\n').count() + 1;
            bad_config(&format!("line {line}: {reason}"))
        }
        None => bad_config(reason),
    }
}

impl Config {
    pub fn parse(text: &str) -> Result<Config, String> {
        let value: toml::Table = text.parse().map_err(|e| syntax_error(text, &e))?;
        let mut groups = BTreeMap::new();
        if let Some(v) = value.get("groups") {
            let t = v
                .as_table()
                .ok_or_else(|| bad_config("groups must be a table"))?;
            for (k, v) in t {
                let n = v
                    .as_integer()
                    .and_then(|n| u32::try_from(n).ok())
                    .filter(|n| *n >= 1)
                    .ok_or_else(|| {
                        let k = cell(k, COMMAND_WIDTH);
                        bad_config(&format!("group {k} needs an integer limit >= 1"))
                    })?;
                groups.insert(k.clone(), n);
            }
        }
        Ok(Config { groups })
    }

    pub fn load() -> Result<Config, String> {
        Config::read(&config_path()?)
    }

    /// Only a missing file means "no config"; any other read error is a bad config.
    pub fn read(path: &Path) -> Result<Config, String> {
        match std::fs::read_to_string(path) {
            Ok(t) => Config::parse(&t),
            Err(e) if matches!(e.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory) => {
                Ok(Config::default())
            }
            Err(e) => Err(bad_config(&format!("cannot read {}: {e}", path.display()))),
        }
    }

    /// Parallel limit for a group: configured, else 1.
    pub fn limit(&self, group: &str) -> u32 {
        self.groups.get(group).copied().unwrap_or(1)
    }
}

/// What `~` means to the caller. For output only: the queue goes by `user_home`.
pub fn home() -> PathBuf {
    match variable("HOME") {
        // The standard library asks the C library then, also for an empty one, which this build must not do:
        // see `database_home`.
        None if cfg!(target_env = "musl") => database_home(uid()).ok().flatten(),
        _ => std::env::home_dir(),
    }
    .unwrap_or_default()
}

/// The home folder that holds the queue, the logs and the group limits.
#[derive(Clone)]
struct QueueHome {
    path: PathBuf,
    /// Whether it is the folder in the user database, and not `HOME`.
    of_user: bool,
}

/// It is the one in the user database, whatever `HOME` says: another folder would be another queue, and the
/// jobs of the two would overlap. An error if the database gave no answer: `HOME` could be such another folder.
///
/// While a directory service is down, its users look like users without an entry. A daemon that was started
/// before that still knows the folder.
fn known_home() -> Result<QueueHome, String> {
    static HOME: OnceLock<Result<QueueHome, String>> = OnceLock::new();
    let look_up = || {
        let entry = database_home(uid())?.or_else(lost::home_of_user);
        let path = choose_home(entry.clone(), home(), uid());
        let of_user = entry.as_ref() == Some(&path);
        Ok(QueueHome { path, of_user })
    };
    HOME.get_or_init(look_up).clone()
}

/// `known_home`. It is known in every command that has no `QRUN_HOME`, because `other_users_home` comes
/// first and ends the others.
pub fn user_home() -> PathBuf {
    known_home().map_or_else(|_| home(), |h| h.path)
}

/// Whether the queue lies in the folder that the user database names, which no `HOME` can change.
pub fn is_home_of_user() -> bool {
    qrun_home().is_none() && known_home().is_ok_and(|h| h.of_user)
}

/// `entry` is the folder in the user database of the user `me`. `HOME` counts only where that names no
/// folder that exists, as for some users in containers, or one that is neither theirs nor writable for
/// them, as for many system accounts. Their own folder counts even if a sandbox keeps them out of it, and so
/// does one that this process may not look at: `HOME` would be a second queue.
fn choose_home(entry: Option<PathBuf>, home: PathBuf, me: u32) -> PathBuf {
    let usable = |p: &Path| match std::fs::metadata(p) {
        Ok(m) => m.is_dir() && (m.uid() == me || writable(p)),
        Err(e) => !matches!(e.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory),
    };
    entry
        .filter(|p| p.is_absolute() && usable(p))
        .unwrap_or(home)
}

fn writable(p: &Path) -> bool {
    CString::new(p.as_os_str().as_bytes())
        // SAFETY: the string is valid for the call and ends with a zero byte.
        .is_ok_and(|p| unsafe { libc::access(p.as_ptr(), libc::W_OK) } == 0)
}

/// A line for a command whose `HOME` is the home folder of another user, such as root's under a `sudo`
/// that keeps `HOME`: it is not in the queue of that user, and the jobs of the two can overlap.
/// An error if it cannot be told which queue is that of this user.
pub fn other_users_home() -> Result<Option<String>, String> {
    if qrun_home().is_some() {
        return Ok(None);
    }
    let queue = known_home()?.path;
    let home = home();
    let Ok(owner) = std::fs::metadata(&home).map(|m| m.uid()) else {
        return Ok(None);
    };
    let other = is_other_users_home(&home, &queue, owner, uid(), database_home);
    Ok(other.then(|| {
        let line = format!(
            "qrun: HOME is {}, the home of another user, but this is the queue in {}: jobs of the two can overlap",
            home.display(),
            queue.display()
        );
        one_line(&line)
    }))
}

/// `owner` owns `home`, and `entry` gives the folder of a user in the user database. Without an answer it
/// counts as the home of its owner: better a line too many than an overlap that nobody hears of.
fn is_other_users_home(
    home: &Path,
    queue: &Path,
    owner: u32,
    me: u32,
    entry: impl Fn(u32) -> Result<Option<PathBuf>, String>,
) -> bool {
    let same = |a: &Path, b: &Path| {
        a == b || matches!((a.canonicalize(), b.canonicalize()), (Ok(a), Ok(b)) if a == b)
    };
    owner != me
        && !same(home, queue)
        && entry(owner).map_or(true, |e| e.is_some_and(|e| same(&e, home)))
}

fn uid() -> u32 {
    // SAFETY: getuid has no preconditions and cannot fail.
    unsafe { libc::getuid() }
}

/// The home folder of a user in the user database, if there is an entry. An error is one line.
///
/// The C library of the static build, musl, knows no user from another source than `/etc/passwd`, such as a
/// directory server. The system's own `getent` does. musl also asks `nscd`, without a time limit, and while
/// a thread waits for that the process cannot even exit. So the static build reads the file itself.
fn database_home(uid: u32) -> Result<Option<PathBuf>, String> {
    if !cfg!(target_env = "musl") {
        return Ok(passwd_home(uid));
    }
    let file = std::fs::read("/etc/passwd").unwrap_or_default();
    if let Some(home) = home_in_entry(&file, uid) {
        return Ok(Some(home));
    }
    let end = Instant::now() + LOOKUP_LIMIT;
    for program in GETENT {
        let mut getent = Command::new(program);
        getent.args(["passwd", &uid.to_string()]);
        match ask_getent(getent.stderr(Stdio::null()), uid, end) {
            Ok(None) => {}
            Ok(home) => return Ok(home),
            Err(e) => {
                let e = format!("qrun: cannot look up the home folder of user {uid}: {e}");
                return Err(one_line(&e));
            }
        }
    }
    Ok(None)
}

/// The home folder in the answer of `getent`. `None` if there is no such program or no such user.
///
/// The program gets nothing from the caller, whose `LD_PRELOAD` could lead to another answer than the next
/// command gets, and so to a second queue.
fn ask_getent(getent: &mut Command, uid: u32, end: Instant) -> Result<Option<PathBuf>, String> {
    let program = getent.get_program().to_string_lossy().into_owned();
    let failed = |e: String| format!("{program}: {e}");
    let child = getent
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .spawn();
    let mut child = match child {
        Ok(c) => c,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(failed(e.to_string())),
    };
    let pid = child.id();
    let answer = in_time(end, move || {
        let mut text = Vec::new();
        let read = child.stdout.take().map(|mut o| o.read_to_end(&mut text));
        // Not an error by itself: a caller that ignores SIGCHLD leaves nothing to wait for.
        let status = child.wait();
        read.transpose().map(|_| (text, status))
    });
    let answer = answer.inspect_err(|_| {
        // SAFETY: kill takes no pointers. The process is our child, which nobody else waits for.
        unsafe { libc::kill(pid as libc::pid_t, libc::SIGKILL) };
    })?;
    let (text, status) = answer.map_err(|e| failed(e.to_string()))?;
    if let Some(home) = home_in_entry(&text, uid) {
        return Ok(Some(home));
    }
    match status {
        // "One or more supplied key could not be found in the database" (getent(1)).
        Ok(s) if s.code() == Some(2) && text.is_empty() => Ok(None),
        Ok(s) if !s.success() => Err(failed(s.to_string())),
        Ok(_) => Err(failed("its answer is not an entry of that user".into())),
        Err(e) => Err(failed(e.to_string())),
    }
}

/// The sixth field of the first line that is an entry of `uid`: `name:password:uid:gid:text:home:shell`. A
/// line with another number of fields has a colon in one of them, and nobody can tell which is which. A line that
/// begins with `#`, `+` or `-` is a comment or a rule for `compat` of glibc, which takes none of them for an entry.
fn home_in_entry(text: &[u8], uid: u32) -> Option<PathBuf> {
    let uid = uid.to_string();
    let lines = text.split(|b| *b == b'\n');
    let mut entries = lines.filter(|l| !matches!(l.first(), Some(b'#' | b'+' | b'-')));
    entries.find_map(|line| {
        let fields: Vec<&[u8]> = line.split(|b| *b == b':').collect();
        match fields[..] {
            [_, _, u, _, _, home, _] if u == uid.as_bytes() => Some(OsStr::from_bytes(home).into()),
            _ => None,
        }
    })
}

/// What `f` gives, if it does so before `end`. If not, its thread is left behind.
fn in_time<T: Send + 'static>(
    end: Instant,
    f: impl FnOnce() -> T + Send + 'static,
) -> Result<T, String> {
    let (done, wait) = mpsc::channel();
    std::thread::Builder::new()
        .spawn(move || done.send(f()))
        .map_err(|e| format!("cannot start a thread: {e}"))?;
    wait.recv_timeout(end.saturating_duration_since(Instant::now()))
        .map_err(|_| {
            let limit = LOOKUP_LIMIT.as_secs();
            format!("the user database did not answer within {limit} seconds")
        })
}

/// The home folder of a user in the user database, as the C library sees it.
fn passwd_home(uid: u32) -> Option<PathBuf> {
    let mut buf: Vec<libc::c_char> = vec![0; 1024];
    loop {
        // SAFETY: all zeros is a valid `passwd`, whose pointers are then null.
        let mut entry: libc::passwd = unsafe { std::mem::zeroed() };
        let mut found = std::ptr::null_mut();
        // SAFETY: every pointer is valid for the call, and the length is that of `buf`.
        let r =
            unsafe { libc::getpwuid_r(uid, &mut entry, buf.as_mut_ptr(), buf.len(), &mut found) };
        match r {
            libc::EINTR => {}
            libc::ERANGE if buf.len() < 1 << 20 => buf.resize(buf.len() * 2, 0),
            0 if !found.is_null() && !entry.pw_dir.is_null() => {
                // SAFETY: `pw_dir` points to a string in `buf` that ends with a zero byte.
                let dir = unsafe { CStr::from_ptr(entry.pw_dir) };
                return Some(OsStr::from_bytes(dir.to_bytes()).into());
            }
            _ => return None,
        }
    }
}

/// Where the files lie that do not depend on the task.
#[derive(Clone, Debug, PartialEq)]
struct Places {
    config: PathBuf,
    cache: PathBuf,
    daemon: PathBuf,
}

fn places(qrun_config: Option<PathBuf>, qrun_home: Option<PathBuf>, home: &Path) -> Places {
    let (cache, daemon) = match qrun_home {
        Some(p) => (p.clone(), p.join("daemon")),
        None => (home.join(".cache/qrun"), home.join(".local/state/qrun")),
    };
    Places {
        config: qrun_config.unwrap_or_else(|| home.join(".config/qrun/config.toml")),
        cache,
        daemon,
    }
}

/// An error if this takes the home folder and nobody knows it: other limits could hold there.
pub fn config_path() -> Result<PathBuf, String> {
    let named = variable("QRUN_CONFIG").map(PathBuf::from);
    let home = match named {
        Some(_) => PathBuf::new(),
        None => known_home()?.path,
    };
    Ok(places(named, None, &home).config)
}

/// The places of a process that is the daemon, and the path that its directory had when it entered it.
static ENTERED: OnceLock<(Places, PathBuf)> = OnceLock::new();

/// Make the daemon's directory `dir`, a path without links, the working directory of this process, which is the daemon.
/// From now on `daemon_dir` is `.`: whatever becomes of the path, the daemon stays in this directory and never writes
/// into another one that has taken its place.
pub fn enter(dir: &Path) -> io::Result<()> {
    let Places { config, cache, .. } = queue_places();
    let own = Places {
        config,
        // A link in it can be turned to another queue.
        cache: lost::canonical(&cache).unwrap_or(cache),
        daemon: ".".into(),
    };
    std::env::set_current_dir(dir)?;
    let _ = ENTERED.set((own, dir.into()));
    Ok(())
}

/// The path of a file in `daemon_dir` for whoever reads it. In the daemon that is the one it had at the start.
pub fn named(path: &Path) -> PathBuf {
    match (ENTERED.get(), path.strip_prefix(".")) {
        // Not `join`, which ends the path with a slash if nothing is left.
        (Some((_, dir)), Ok(inside)) => dir.components().chain(inside.components()).collect(),
        _ => path.into(),
    }
}

/// Where the queue lies. With `QRUN_HOME` the home folder is not looked up for it.
fn queue_places() -> Places {
    if let Some((own, _)) = ENTERED.get() {
        return own.clone();
    }
    let named = qrun_home();
    let home = match named {
        Some(_) => PathBuf::new(),
        None => user_home(),
    };
    places(None, named, &home)
}

/// `QRUN_HOME`, if set. Absolute, because the daemon does not run in the caller's directory.
pub fn qrun_home() -> Option<PathBuf> {
    let p = PathBuf::from(variable("QRUN_HOME")?);
    Some(std::path::absolute(&p).unwrap_or(p))
}

/// Cache directory (`QRUN_HOME` or `~/.cache/qrun`).
pub fn cache_dir() -> PathBuf {
    queue_places().cache
}

/// The daemon's own directory (`QRUN_HOME/daemon` or `~/.local/state/qrun`).
pub fn daemon_dir() -> PathBuf {
    queue_places().daemon
}

/// `daemon_dir` of a process with these variables, if `HOME` is what its `user_home` gave.
pub fn daemon_dir_of(qrun_home: Option<PathBuf>, home: &Path) -> PathBuf {
    places(None, qrun_home, home).daemon
}

pub fn daemon_config() -> PathBuf {
    daemon_dir().join("pueue.yml")
}

pub fn daemon_socket() -> PathBuf {
    daemon_dir().join("socket")
}

pub fn daemon_log() -> PathBuf {
    daemon_dir().join("daemon.log")
}

/// The file with the number of the newest task. Beside the queue, so that it outlives a cleared cache.
pub fn last_id() -> PathBuf {
    daemon_dir().join("last-id")
}

/// One file for each `run` or `wait` that goes on inside a job: see `deadlock`.
pub fn waits() -> PathBuf {
    daemon_dir().join("waits")
}

/// One file for each unfinished task: see `waited`.
pub fn waited() -> PathBuf {
    daemon_dir().join("waited")
}

/// One file for each unfinished task that belongs to a project: see `project`.
pub fn projects() -> PathBuf {
    daemon_dir().join("projects")
}

pub fn log_dir() -> PathBuf {
    cache_dir().join("logs")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::Permissions;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn home_counts_only_without_a_folder_in_the_user_database() {
        let dir = std::env::temp_dir().join(format!("qrun-unit-home-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("file");
        std::fs::write(&file, "").unwrap();
        let choose = |entry: Option<&Path>, home: &str| {
            choose_home(entry.map(PathBuf::from), PathBuf::from(home), uid())
        };
        let same = choose(Some(&dir), dir.to_str().unwrap());
        let other = ["/a", "/b", ""].map(|home| choose(Some(&dir), home));
        let missing = dir.join("missing");
        let none = [
            None,
            Some(Path::new("")),
            Some(Path::new("relative")),
            Some(&missing),
            Some(&file),
        ]
        .map(|entry| choose(entry, "/a"));
        let _ = std::fs::remove_dir_all(&dir);

        assert_eq!(same, dir);
        assert_eq!(other, [&dir; 3].map(|d| d.clone()));
        assert_eq!(none, [(); 5].map(|_| PathBuf::from("/a")));
    }

    /// `me + 1` stands for a system account that shares a folder of somebody else.
    #[test]
    fn home_counts_where_the_folder_is_neither_owned_nor_writable() {
        let dir = std::env::temp_dir().join(format!("qrun-unit-owner-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let me = std::fs::metadata(&dir).unwrap().uid();
        let choose = |mode: u32, me: u32| {
            std::fs::set_permissions(&dir, Permissions::from_mode(mode)).unwrap();
            choose_home(Some(dir.clone()), "/a".into(), me)
        };
        let own = [0o700, 0o500, 0].map(|mode| choose(mode, me));
        let shared = choose(0o700, me + 1);
        let foreign = choose(0o500, me + 1);
        let inside = dir.join("home");
        choose(0, me);
        let hidden = choose_home(Some(inside.clone()), "/a".into(), me);
        choose(0o700, me);
        let _ = std::fs::remove_dir_all(&dir);

        assert_eq!(own, [&dir; 3].map(|d| d.clone()));
        assert_eq!(shared, dir);
        assert_eq!(foreign, Path::new("/a"));
        assert_eq!(hidden, inside);
    }

    /// Root under a `sudo` that keeps `HOME` has its own queue, and is told so.
    #[test]
    fn root_with_the_home_of_a_user_is_told_of_the_other_queue() {
        let entry = |uid| match uid {
            0 => Ok(Some(PathBuf::from("/no/root"))),
            1000 => Ok(Some(PathBuf::from("/no/me"))),
            1002 => Err("no answer".to_string()),
            _ => Ok(None),
        };
        let told = |home: &str, queue: &str, owner, me| {
            is_other_users_home(Path::new(home), Path::new(queue), owner, me, entry)
        };
        assert!(told("/no/me", "/no/root", 1000, 0));
        assert!(told("/no/me/", "/no/root", 1000, 0));
        // Nobody can tell whose home it is.
        assert!(told("/no/him", "/no/root", 1002, 0));
        // Its own `HOME`, a folder that is nobody's home, one whose owner has no entry, and root in the
        // queue of that `HOME`.
        assert!(!told("/no/root", "/no/root", 0, 0));
        assert!(!told("/no/tmp", "/no/me", 0, 1000));
        assert!(!told("/no/ci", "/no/root", 1001, 0));
        assert!(!told("/no/me", "/no/me", 1000, 0));
    }

    #[test]
    fn default_places_and_those_of_qrun_home() {
        let home = Path::new("/home/me");
        assert_eq!(
            places(None, None, home),
            Places {
                config: "/home/me/.config/qrun/config.toml".into(),
                cache: "/home/me/.cache/qrun".into(),
                daemon: "/home/me/.local/state/qrun".into(),
            }
        );
        assert_eq!(
            places(Some("/c.toml".into()), Some("/q".into()), home),
            Places {
                config: "/c.toml".into(),
                cache: "/q".into(),
                daemon: "/q/daemon".into(),
            }
        );
    }

    #[test]
    fn the_user_database_is_read() {
        let o = Command::new("sh")
            .args(["-c", "eval \"printf %s ~$(id -un)\""])
            .output()
            .unwrap();
        let want = PathBuf::from(OsStr::from_bytes(&o.stdout));
        assert_eq!(database_home(uid()), Ok(Some(want)));
    }

    fn getent_says(script: &str, end: Instant) -> Result<Option<PathBuf>, String> {
        ask_getent(Command::new("sh").args(["-c", script]), 5001, end)
    }

    #[test]
    fn the_answer_of_getent_is_read() {
        let says = |script: &str| getent_says(script, Instant::now() + Duration::from_secs(60));
        let home = |s: &str| Ok(Some(PathBuf::from(s)));
        let dora = "dora:x:5001:5001:Dora:/home/dora:/bin/sh";
        assert_eq!(says(&format!("echo {dora}")), home("/home/dora"));
        assert_eq!(says(&format!("printf %s {dora}")), home("/home/dora"));
        // The first entry of the user, whatever else is there.
        let lines = "'a note\nbob:x:5002:5001::/home/bob:\ndora:x:5001:1::/a:\ndo:x:5001:1::/b:\n'";
        assert_eq!(says(&format!("printf {lines}")), home("/a"));
        for start in ["#", "+", "-"] {
            let off = format!("{start}dora:x:5001:5001::/old:/bin/sh");
            assert_eq!(
                says(&format!("echo '{off}'; echo {dora}")),
                home("/home/dora")
            );
            assert_eq!(home_in_entry(off.as_bytes(), 5001), None, "{off}");
        }
        // `choose_home` turns these two down, as it does with those of the C library.
        assert_eq!(says("echo dora:x:5001:5001:::/bin/sh"), home(""));
        assert_eq!(says("echo dora:x:5001:5001::home:"), home("home"));

        assert_eq!(says("exit 2"), Ok(None));
        let none = ask_getent(&mut Command::new("/no/getent"), 5001, Instant::now());
        assert_eq!(none, Ok(None));

        let odd = "sh: its answer is not an entry of that user";
        for script in [
            "true",
            "echo",
            "echo dora:x:5001:5001:Dora:/home/dora",
            "echo dora:x:5001:5001:Dora: the first:/home/dora:/bin/sh",
            "echo bob:x:5002:5001:Bob:/home/bob:/bin/sh",
        ] {
            assert_eq!(says(script), Err(odd.to_string()), "{script}");
        }
        for script in ["exit 1", "exit 127", "kill -9 $$", "echo what; exit 2"] {
            let e = says(script).unwrap_err();
            assert!(e.starts_with("sh: ") && !e.contains('\n'), "{script}: {e}");
        }
        let closed = ask_getent(&mut Command::new("/"), 5001, Instant::now()).unwrap_err();
        assert!(closed.starts_with("/: "), "{closed}");
    }

    #[test]
    fn getent_gets_nothing_of_the_caller() {
        assert!(std::env::var_os("HOME").is_some(), "for this test");
        let script = r#"echo "dora:x:5001:5001:${PATH%:*}:/home$HOME:""#;
        let end = Instant::now() + Duration::from_secs(60);
        assert_eq!(getent_says(script, end), Ok(Some("/home".into())));
    }

    #[test]
    fn a_getent_that_hangs_is_ended() {
        let (mut read, write) = std::io::pipe().unwrap();
        let mut c = Command::new("sh");
        c.args(["-c", "sleep 30 >/dev/null 2>&1; echo lived >&2"])
            .stderr(write);
        let answer = ask_getent(&mut c, 5001, Instant::now());
        // It holds the other end of the pipe too.
        drop(c);
        let no = "the user database did not answer within 5 seconds";
        assert_eq!(answer, Err(no.to_string()));
        // Ends when the process has.
        let mut said = String::new();
        read.read_to_string(&mut said).unwrap();
        assert_eq!(said, "");
    }

    /// Runs itself again under another `HOME` and compares the paths. Nothing is opened there, because
    /// without `QRUN_HOME` they are those of the queue of whoever runs the tests.
    #[test]
    fn another_home_is_the_same_queue() {
        const CHILD: &str = "QRUN_TEST_PRINT_PLACES";
        if std::env::var_os(CHILD).is_some() {
            let config = config_path().unwrap();
            let all = Places {
                config,
                ..queue_places()
            };
            println!("home {:?}, {all:?}", home());
            return;
        }
        let under = |home: &str, empty: bool| {
            let mut c = Command::new(std::env::current_exe().unwrap());
            c.args(["--exact", "--nocapture"])
                .arg("config::tests::another_home_is_the_same_queue")
                .env(CHILD, "1")
                .env("HOME", home);
            for name in ["QRUN_HOME", "QRUN_CONFIG"] {
                match empty {
                    true => c.env(name, ""),
                    false => c.env_remove(name),
                };
            }
            let o = c.output().unwrap();
            let text = String::from_utf8(o.stdout).unwrap();
            let start = format!("home {home:?}, ");
            let (_, places) = text.split_once(&start).expect("the paths");
            places.lines().next().unwrap().to_string()
        };
        let want = places(None, None, &database_home(uid()).unwrap().unwrap());
        for home in ["/no/a", "/no/b"] {
            for empty in [false, true] {
                assert_eq!(under(home, empty), format!("{want:?}"));
            }
        }
    }

    /// Runs itself again with an empty variable, because the tests of one process share theirs.
    #[test]
    fn an_empty_qrun_config_counts_as_not_set() {
        const CHILD: &str = "QRUN_TEST_PRINT_CONFIG_PATH";
        if std::env::var_os(CHILD).is_some() {
            println!("config path {:?}", config_path().unwrap());
            return;
        }
        let mut c = std::process::Command::new(std::env::current_exe().unwrap());
        c.args(["--exact", "--nocapture"])
            .arg("config::tests::an_empty_qrun_config_counts_as_not_set")
            .env(CHILD, "1");
        let empty = c.env("QRUN_CONFIG", "").output().unwrap();
        let unset = c.env_remove("QRUN_CONFIG").output().unwrap();
        let [empty, unset] = [empty, unset].map(|o| {
            let text = String::from_utf8(o.stdout).unwrap();
            let (_, path) = text.split_once("config path ").expect("the path");
            path.lines().next().unwrap().to_string()
        });
        assert!(empty.ends_with("/.config/qrun/config.toml\""), "{empty}");
        assert_eq!(empty, unset);
    }

    #[test]
    fn parses_groups() {
        let c = Config::parse("[groups]\ngpu = 1\ncpu = 2\n").unwrap();
        assert_eq!(c.limit("cpu"), 2);
        assert_eq!(c.limit("gpu"), 1);
        assert_eq!(c.limit("other"), 1);
    }

    #[test]
    fn rejects_bad_limit() {
        assert!(Config::parse("[groups]\ngpu = 0\n").is_err());
        assert!(Config::parse("[groups]\ngpu = \"x\"\n").is_err());
    }

    #[test]
    fn a_limit_has_32_bits() {
        let parse = |n: &str| Config::parse(&format!("[groups]\ngpu = {n}\n"));
        assert_eq!(parse("4294967295").unwrap().limit("gpu"), u32::MAX);
        for n in ["4294967296", "4294967297", "9223372036854775807", "-1"] {
            assert_eq!(
                parse(n).unwrap_err(),
                "qrun: bad config: group gpu needs an integer limit >= 1",
                "{n}"
            );
        }
        // Beyond TOML's own integers of 64 bits it is a syntax error.
        assert_eq!(
            parse("9223372036854775808").unwrap_err(),
            "qrun: bad config: line 2: number too large to fit in target type"
        );
    }

    #[test]
    fn errors_are_one_line() {
        assert_eq!(
            Config::parse("[groups]\ngpu = = 1\n").unwrap_err(),
            "qrun: bad config: line 2: invalid string, expected `\"`, `'`"
        );
        assert_eq!(
            Config::parse("[groups]\n\"a\\nb\" = 0\n").unwrap_err(),
            "qrun: bad config: group a b needs an integer limit >= 1"
        );
        let text = format!("[groups]\n{} = 0\n", "x".repeat(3000));
        assert_eq!(
            Config::parse(&text).unwrap_err(),
            format!(
                "qrun: bad config: group {}… needs an integer limit >= 1",
                "x".repeat(59)
            )
        );
    }

    #[test]
    fn syntax_error_always_has_a_reason() {
        assert_eq!(
            Config::parse("[groups]\ngpu =").unwrap_err(),
            "qrun: bad config: line 2: not valid TOML"
        );
    }

    #[test]
    fn rejects_groups_that_is_not_a_table() {
        for text in ["groups = 3\n", "[[groups]]\ngpu = 1\n"] {
            assert_eq!(
                Config::parse(text).unwrap_err(),
                "qrun: bad config: groups must be a table"
            );
        }
    }

    #[test]
    fn only_a_missing_file_is_no_config() {
        let dir = std::env::temp_dir().join(format!("qrun-unit-config-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("config.toml");
        let missing = Config::read(&file);
        std::fs::write(&file, "").unwrap();
        let under_a_file = Config::read(&file.join("config.toml"));
        // A directory exists but cannot be read as a file, whatever user runs the test.
        let unreadable = Config::read(&dir);
        let _ = std::fs::remove_dir_all(&dir);

        assert_eq!(missing, Ok(Config::default()));
        assert_eq!(under_a_file, Ok(Config::default()));
        let err = unreadable.unwrap_err();
        let want = format!("qrun: bad config: cannot read {}: ", dir.display());
        assert!(err.starts_with(&want), "{err}");
    }
}
