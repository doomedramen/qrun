//! Group limits from `~/.config/qrun/config.toml`:
//!
//! ```toml
//! [groups]
//! gpu = 1
//! cpu = 2
//! ```
use crate::fmt::one_line;
use std::collections::BTreeMap;
use std::ffi::{CStr, OsStr, OsString};
use std::io::ErrorKind;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

pub const DEFAULT_GROUP: &str = "heavy";

/// An environment variable of qrun. An empty one counts as not set.
fn variable(name: &str) -> Option<OsString> {
    std::env::var_os(name).filter(|v| !v.is_empty())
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
                    .ok_or_else(|| bad_config(&format!("group {k} needs an integer limit >= 1")))?;
                groups.insert(k.clone(), n);
            }
        }
        Ok(Config { groups })
    }

    pub fn load() -> Result<Config, String> {
        Config::read(&config_path())
    }

    /// Only a missing file means "no config"; any other read error is a bad config.
    fn read(path: &Path) -> Result<Config, String> {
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
    std::env::home_dir().unwrap_or_default()
}

/// The home folder that holds the queue, the logs and the group limits. It is the one in the user
/// database, whatever `HOME` says: another folder would be another queue, and the jobs of the two
/// would overlap.
pub fn user_home() -> PathBuf {
    static HOME: OnceLock<PathBuf> = OnceLock::new();
    HOME.get_or_init(|| choose_home(database_home(), home()))
        .clone()
}

/// `entry` is the folder in the user database. `HOME` counts only where that names no folder that
/// exists, as for some users in containers. An entry that this process may not look at still counts.
fn choose_home(entry: Option<PathBuf>, home: PathBuf) -> PathBuf {
    let missing = |p: &Path| match std::fs::metadata(p) {
        Ok(m) => !m.is_dir(),
        Err(e) => matches!(e.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory),
    };
    entry
        .filter(|p| p.is_absolute() && !missing(p))
        .unwrap_or(home)
}

/// The home folder of this process's user in the user database, if it has an entry there.
fn database_home() -> Option<PathBuf> {
    let mut buf: Vec<libc::c_char> = vec![0; 1024];
    loop {
        // SAFETY: all zeros is a valid `passwd`, whose pointers are then null.
        let mut entry: libc::passwd = unsafe { std::mem::zeroed() };
        let mut found = std::ptr::null_mut();
        // SAFETY: every pointer is valid for the call, and the length is that of `buf`.
        let r = unsafe {
            libc::getpwuid_r(
                libc::getuid(),
                &mut entry,
                buf.as_mut_ptr(),
                buf.len(),
                &mut found,
            )
        };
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
#[derive(Debug, PartialEq)]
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

fn own_places() -> Places {
    let qrun_config = variable("QRUN_CONFIG").map(PathBuf::from);
    places(qrun_config, qrun_home(), &user_home())
}

pub fn config_path() -> PathBuf {
    own_places().config
}

/// `QRUN_HOME`, if set. Absolute, because the daemon does not run in the caller's directory.
pub fn qrun_home() -> Option<PathBuf> {
    let p = PathBuf::from(variable("QRUN_HOME")?);
    Some(std::path::absolute(&p).unwrap_or(p))
}

/// Cache directory (`QRUN_HOME` or `~/.cache/qrun`).
pub fn cache_dir() -> PathBuf {
    own_places().cache
}

/// The daemon's own directory (`QRUN_HOME/daemon` or `~/.local/state/qrun`).
pub fn daemon_dir() -> PathBuf {
    own_places().daemon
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

pub fn log_dir() -> PathBuf {
    cache_dir().join("logs")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command;

    #[test]
    fn home_counts_only_without_a_folder_in_the_user_database() {
        let dir = std::env::temp_dir().join(format!("qrun-unit-home-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("file");
        std::fs::write(&file, "").unwrap();
        let choose = |entry: Option<&Path>, home: &str| {
            choose_home(entry.map(PathBuf::from), PathBuf::from(home))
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
        assert_eq!(database_home(), Some(want));
    }

    /// Runs itself again under another `HOME` and compares the paths. Nothing is opened there, because
    /// without `QRUN_HOME` they are those of the queue of whoever runs the tests.
    #[test]
    fn another_home_is_the_same_queue() {
        const CHILD: &str = "QRUN_TEST_PRINT_PLACES";
        if std::env::var_os(CHILD).is_some() {
            println!("home {:?}, {:?}", home(), own_places());
            return;
        }
        let under = |home: &str| {
            let o = Command::new(std::env::current_exe().unwrap())
                .args(["--exact", "--nocapture"])
                .arg("config::tests::another_home_is_the_same_queue")
                .env(CHILD, "1")
                .env("HOME", home)
                .env_remove("QRUN_HOME")
                .env_remove("QRUN_CONFIG")
                .output()
                .unwrap();
            let text = String::from_utf8(o.stdout).unwrap();
            let start = format!("home {home:?}, ");
            let (_, places) = text.split_once(&start).expect("the paths");
            places.lines().next().unwrap().to_string()
        };
        let want = places(None, None, &database_home().unwrap());
        for home in ["/no/a", "/no/b"] {
            assert_eq!(under(home), format!("{want:?}"));
        }
    }

    /// Runs itself again with an empty variable, because the tests of one process share theirs.
    #[test]
    fn an_empty_qrun_config_counts_as_not_set() {
        const CHILD: &str = "QRUN_TEST_PRINT_CONFIG_PATH";
        if std::env::var_os(CHILD).is_some() {
            println!("config path {:?}", config_path());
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
            "qrun: bad config: group a, b needs an integer limit >= 1"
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
