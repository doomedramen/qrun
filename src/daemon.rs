//! The built-in daemon: pueue's daemon run inside qrun, and starting it when a command needs it.
use crate::config;
use crate::pueue::{Client, Error, Probe, Result};
use pueue_lib::Settings;
use std::fs::{self, File, OpenOptions, TryLockError};
use std::io::{self, ErrorKind};
use std::os::unix::fs::DirBuilderExt;
use std::os::unix::net::SocketAddr;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

/// How long a command waits for a daemon it started.
const START_LIMIT: Duration = Duration::from_secs(10);
/// How long a new daemon waits for the one before it to end. Below `START_LIMIT`, so that the
/// command that started it still sees why it gave up.
const HANDOVER_LIMIT: Duration = Duration::from_secs(5);
const POLL: Duration = Duration::from_millis(20);
/// A `daemon.log` larger than this is started afresh with the next daemon.
const LOG_LIMIT: u64 = 1_000_000;

fn file(name: &str) -> PathBuf {
    config::daemon_dir().join(name)
}

/// The system limits the path of a socket to about 100 bytes. pueue would notice only after it has
/// written its other files.
fn check_socket_path() -> Result<()> {
    let path = config::daemon_socket();
    match SocketAddr::from_pathname(&path) {
        Ok(_) => Ok(()),
        Err(_) => Err(Error::fail(format!(
            "qrun: the path of the daemon's socket is too long for this system: {}",
            path.display()
        ))),
    }
}

/// Create the daemon's directory, for this user only: the queue holds every job's environment.
/// The mode of an existing directory is the user's choice.
fn create_dir(dir: &Path) -> io::Result<()> {
    if let Some(parent) = dir.parent() {
        fs::create_dir_all(parent)?;
    }
    match fs::DirBuilder::new().mode(0o700).create(dir) {
        Err(e) if e.kind() == ErrorKind::AlreadyExists && dir.is_dir() => Ok(()),
        r => r,
    }
}

/// Held by one qrun process at a time, while it starts the daemon and while it queues a task.
pub struct Lock {
    _file: File,
}

pub fn lock() -> Result<Lock> {
    check_socket_path()?;
    let dir = config::cache_dir();
    let path = dir.join("lock");
    let open = || {
        fs::create_dir_all(&dir)?;
        let file = OpenOptions::new().create(true).append(true).open(&path)?;
        file.lock()?;
        Ok(Lock { _file: file })
    };
    open().map_err(|e: io::Error| Error::daemon(&format!("cannot lock {}: {e}", path.display())))
}

/// See to it that a daemon answers and that all its groups run. Starts one if there is none.
pub fn ready(client: &Client) -> Result<()> {
    match client.probe()? {
        Probe::Answers { paused } if paused.is_empty() => Ok(()),
        _ => ensure(client, &lock()?),
    }
}

/// `ready` for a caller that holds the lock.
pub fn ensure(client: &Client, _lock: &Lock) -> Result<()> {
    let paused = match client.probe()? {
        Probe::Answers { paused } => paused,
        Probe::Silent(_) => start(client)?,
    };
    // pueue pauses a group that held unfinished jobs when its daemon stopped. qrun never pauses
    // one, so every paused group is such a leftover, whoever started the daemon.
    for group in paused {
        client.resume(&group)?;
    }
    Ok(())
}

/// Start the daemon, wait until it answers, and return its paused groups.
fn start(client: &Client) -> Result<Vec<String>> {
    let dir = config::daemon_dir();
    create_dir(&dir)
        .map_err(|e| Error::daemon(&format!("cannot create {}: {e}", dir.display())))?;
    let log = config::daemon_log();
    let mut log_start = fs::metadata(&log).map_or(0, |m| m.len());
    if log_start > LOG_LIMIT {
        let _ = fs::remove_file(&log);
        log_start = 0;
    }
    let mut child = None;
    let deadline = Instant::now() + START_LIMIT;
    loop {
        // Something that accepts connections but does not answer is a daemon in trouble: wait for
        // it to answer or to end, never start a second one beside it.
        if child.is_none() && client.unreachable().is_some() {
            let out = OpenOptions::new()
                .create(true)
                .append(true)
                .open(&log)
                .map_err(|e| Error::daemon(&format!("cannot write its log: {e}")))?;
            let started =
                spawn(out).map_err(|e| Error::daemon(&format!("cannot start it: {e}")))?;
            child = Some(started);
        }
        // Asked before the probe: when the child has ended because another daemon was faster, that
        // one answers now.
        let ended = child
            .as_mut()
            .and_then(|c: &mut Child| c.try_wait().ok().flatten());
        let silent = match client.probe()? {
            Probe::Answers { paused } => {
                if let Some(mut c) = child {
                    // This process may live as long as the daemon, and must not leave it a zombie.
                    std::thread::spawn(move || c.wait());
                }
                return Ok(paused);
            }
            Probe::Silent(reason) => reason,
        };
        if let Some(status) = ended {
            let reason = last_error(&log, log_start)
                .unwrap_or_else(|| format!("it ended at once ({status})"));
            return Err(Error::daemon(&reason));
        }
        if Instant::now() > deadline {
            let secs = START_LIMIT.as_secs();
            return Err(Error::daemon(&format!("no answer in {secs}s: {silent}")));
        }
        std::thread::sleep(POLL);
    }
}

/// The reason a daemon gave for ending, from what it has logged since byte `from`.
fn last_error(log: &Path, from: u64) -> Option<String> {
    let bytes = fs::read(log).ok()?;
    let new = String::from_utf8_lossy(bytes.get(from as usize..)?).into_owned();
    new.lines()
        .rev()
        .find_map(|l| l.strip_prefix("qrun: "))
        .map(String::from)
}

/// Run `qrun daemon` detached from everything that belongs to the caller: its terminal session, its
/// directory, its open files and its environment.
fn spawn(out: File) -> io::Result<Child> {
    let err = out.try_clone()?;
    keep_open_files_from_children();
    let mut cmd = Command::new(std::env::current_exe()?);
    cmd.arg("daemon")
        .current_dir("/")
        .env_clear()
        .env("HOME", config::home())
        .env("PATH", "/usr/bin:/bin:/usr/sbin:/sbin")
        .env("NO_COLOR", "1")
        .stdin(Stdio::null())
        .stdout(out)
        .stderr(err);
    if let Some(home) = config::qrun_home() {
        cmd.env("QRUN_HOME", home);
    }
    // SAFETY: setsid is async-signal-safe, and the closure touches no memory of the parent.
    unsafe {
        cmd.pre_exec(|| match libc::setsid() {
            -1 => Err(io::Error::last_os_error()),
            _ => Ok(()),
        });
    }
    cmd.spawn()
}

/// Files the caller passed on beside stdin, stdout and stderr (a shell's `3>&1`, make's jobserver)
/// would stay open in the daemon, and whoever reads such a pipe would wait for the daemon's end.
fn keep_open_files_from_children() {
    let Ok(open) = fs::read_dir("/dev/fd") else {
        return;
    };
    let fds: Vec<i32> = open
        .flatten()
        .filter_map(|e| e.file_name().to_str()?.parse().ok())
        .filter(|fd| *fd > 2)
        .collect();
    for fd in fds {
        // SAFETY: only sets a flag. A descriptor closed in the meantime gives an ignored error.
        unsafe { libc::fcntl(fd, libc::F_SETFD, libc::FD_CLOEXEC) };
    }
}

fn settings() -> Settings {
    let dir = config::daemon_dir();
    let mut s = Settings::default();
    s.shared.pueue_directory = Some(dir.clone());
    s.shared.runtime_directory = Some(dir.clone());
    s.shared.unix_socket_path = Some(config::daemon_socket());
    // Left unset, pueue would apply the aliases of the user's own pueue to our jobs.
    s.shared.alias_file = Some(dir.join("no-aliases"));
    s
}

/// Take the lock that a daemon holds for as long as it lives. It is what keeps two daemons off one
/// queue: one that is stopping gives up its socket shortly before it ends, and `pueue.pid` can name
/// a process that has nothing to do with qrun.
fn lifetime_lock() -> Result<File> {
    let path = file("daemon.lock");
    let failed = |e| Error::fail(format!("qrun: cannot lock {}: {e}", path.display()));
    let file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
        .map_err(failed)?;
    let deadline = Instant::now() + HANDOVER_LIMIT;
    loop {
        match file.try_lock() {
            Ok(()) => return Ok(file),
            Err(TryLockError::WouldBlock) if Instant::now() < deadline => {
                std::thread::sleep(POLL);
            }
            Err(TryLockError::WouldBlock) => {
                return Err(Error::fail("qrun: another daemon is running"));
            }
            Err(TryLockError::Error(e)) => return Err(failed(e)),
        }
    }
}

/// `qrun daemon`: run pueue's daemon in this process until SIGTERM, which ends the process.
pub fn run() -> Result<i32> {
    check_socket_path()?;
    let dir = config::daemon_dir();
    let failed = |what: &str, e: String| {
        let e = crate::fmt::one_line(&e);
        Error::fail(format!("qrun: {what}: {e}"))
    };
    create_dir(&dir).map_err(|e| failed("cannot create the directory", e.to_string()))?;
    let _lock = lifetime_lock()?;
    // Left by a daemon that was killed. pueue refuses to start if any process has this id by now.
    let _ = fs::remove_file(file("pueue.pid"));

    let config = config::daemon_config();
    settings()
        .save(&Some(config.clone()))
        .map_err(|e| failed("cannot write the daemon's config", e.to_string()))?;
    pueue::tracing::install_tracing(1).map_err(|e| failed("cannot log", format!("{e:#}")))?;
    tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .map_err(|e| failed("cannot run the daemon", e.to_string()))?
        .block_on(pueue::daemon::run(Some(config), None, false))
        .map_err(|e| failed("the daemon failed", format!("{e:#}")))?;
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn a_new_directory_is_private_and_an_existing_one_keeps_its_mode() {
        let base = std::env::temp_dir().join(format!("qrun-unit-dir-{}", std::process::id()));
        let mode = |p: &Path| fs::metadata(p).unwrap().permissions().mode() & 0o777;
        let new = base.join("a/daemon");
        create_dir(&new).unwrap();
        let created = mode(&new);
        fs::set_permissions(&new, fs::Permissions::from_mode(0o750)).unwrap();
        create_dir(&new).unwrap();
        let kept = mode(&new);
        let taken = base.join("file");
        fs::write(&taken, "").unwrap();
        let not_a_dir = create_dir(&taken);
        let _ = fs::remove_dir_all(&base);

        assert_eq!(created, 0o700);
        assert_eq!(kept, 0o750);
        assert!(not_a_dir.is_err());
    }

    #[test]
    fn last_error_is_the_newest_qrun_line_of_this_start() {
        let log = std::env::temp_dir().join(format!("qrun-unit-log-{}", std::process::id()));
        let old = "qrun: old\n";
        fs::write(&log, format!("{old}INFO x\nqrun: new one\nnote\n")).unwrap();
        let this = last_error(&log, old.len() as u64);
        fs::write(&log, format!("{old}INFO x\n")).unwrap();
        let none = last_error(&log, old.len() as u64);
        let _ = fs::remove_file(&log);

        assert_eq!(this.as_deref(), Some("new one"));
        assert_eq!(none, None);
    }

    #[test]
    fn every_path_of_the_daemon_is_in_its_directory() {
        let dir = config::daemon_dir();
        let s = settings().shared;
        for p in [
            s.pueue_directory(),
            s.runtime_directory(),
            s.unix_socket_path().unwrap(),
            s.alias_file(),
            s.pid_path(),
            s.daemon_cert(),
            s.daemon_key(),
            s.shared_secret_path(),
        ] {
            assert!(p.starts_with(&dir), "{}", p.display());
        }
    }
}
