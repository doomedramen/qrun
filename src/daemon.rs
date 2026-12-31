//! The built-in daemon: pueue's daemon run inside qrun, and starting it when a command needs it.
use crate::config::{self, Config};
use crate::fmt::one_line;
use crate::jobs;
use crate::launch::{self, Daemon, Launched, Starting};
use crate::lost;
use crate::out;
use crate::owner;
use crate::pueue::{forbidden, Client, Error, Probe, Result};
use crate::quote::quote;
use crate::results;
use crate::sandbox::{self, Blame, Fate};
use pueue_lib::secret::init_shared_secret;
use pueue_lib::Settings;
use std::fs::{self, File, OpenOptions, TryLockError};
use std::io::{self, ErrorKind, Read, Seek, SeekFrom, Write};
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt, PermissionsExt};
use std::os::unix::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

/// How long a command waits for a daemon it started.
const START_LIMIT: Duration = Duration::from_secs(10);
/// How long a new daemon waits for the one before it to end. Below `START_LIMIT`, so that the
/// command that started it still sees why it gave up.
const HANDOVER_LIMIT: Duration = Duration::from_secs(5);
const POLL: Duration = Duration::from_millis(20);
/// The pause between two looks for a daemon whose directory is gone. Each asks launchd, or reads all of `/proc`.
const GONE_POLL: Duration = Duration::from_millis(250);
/// The longest pause between two tries at a daemon that listens but does not answer. pueue logs each try.
const SLOW_POLL: Duration = Duration::from_secs(1);
/// A daemon that has held no unfinished task for this long ends itself. Only so does an upgrade of
/// qrun reach the daemon: no command ever stops one.
const IDLE_LIMIT: Duration = Duration::from_secs(600);
/// What the user is told about a daemon that ends sooner (`end_when_idle`): two of its looks at the queue.
const OUTSIDE_LIMIT: Duration = Duration::from_secs(20);
/// A `daemon.log` larger than this is started afresh by the next daemon.
const LOG_LIMIT: u64 = 1_000_000;
/// What a line in `daemon.log` begins with that the command prints which started the daemon. Not with
/// `qrun: `, which is the reason why a daemon has ended.
const NOTE: &str = "qrun note: ";
/// How many bytes pueue gives a new secret.
const SECRET_LEN: u64 = 512;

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

/// Create a directory for this user only: the daemon's, whose queue holds every job's environment, the cache folder, or
/// the one for the logs. The mode of an existing directory is the user's choice.
pub fn create_private_dir(dir: &Path) -> io::Result<()> {
    match dir.parent() {
        // The others can lie in it.
        Some(parent) if parent == config::cache_dir() => create_private_dir(parent)?,
        Some(parent) => fs::create_dir_all(parent)?,
        None => {}
    }
    match fs::DirBuilder::new().mode(0o700).create(dir) {
        // Whatever the error is: not every system says of each directory that it exists.
        Err(_) if dir.is_dir() => Ok(()),
        r => r,
    }
}

/// Whether this is a file, not a link or a folder, that belongs to this user. What qrun finds by listing a folder it
/// deletes only then. The caller has not followed links.
pub fn is_own_file(m: &fs::Metadata) -> bool {
    // SAFETY: geteuid has no preconditions and cannot fail.
    m.is_file() && m.uid() == unsafe { libc::geteuid() }
}

/// An error if the daemon's directory is gone while a daemon that was started for it still lives: that one has the
/// queue, wherever it is now. One that is just ending is waited for, and so is a directory that is moved back.
fn check_gone() -> Result<()> {
    let dir = config::daemon_dir();
    let deadline = Instant::now() + START_LIMIT;
    while matches!(dir.try_exists(), Ok(false)) {
        match launch::running(&dir) {
            Some(pid) if Instant::now() > deadline => return Err(unreachable(Some(pid))),
            Some(_) => std::thread::sleep(GONE_POLL),
            None => break,
        }
    }
    Ok(())
}

/// `create_private_dir` for the daemon's directory, in a command. It is never made again under a daemon that lives.
fn create_daemon_dir() -> Result<()> {
    check_gone()?;
    let dir = config::daemon_dir();
    create_private_dir(&dir).map_err(|e| Error::no_access("create", &dir, &e))
}

/// Held by one qrun process at a time, while it starts the daemon and while it queues a task, and by
/// a daemon that ends itself.
///
/// It is two locks, always taken in this order. The file in the cache is the one that an older qrun knows, but it can
/// be deleted while somebody holds it or waits for it, and the next process then makes a new one. The daemon's
/// directory is there for as long as its queue is.
pub struct Lock {
    /// `None` only in a daemon whose directory was moved.
    _file: Option<File>,
    /// `None` where the directory cannot be opened or locked: that keeps nobody from the queue.
    _dir: Option<File>,
}

fn open_lock() -> io::Result<File> {
    open_lock_in(&config::cache_dir())
}

/// Only this user may open the file: whoever can read it can lock it, and every command would then wait for them.
fn open_lock_in(dir: &Path) -> io::Result<File> {
    let path = dir.join("lock");
    // In a sticky folder that others can write to, Linux lets nobody, not even root, open somebody else's
    // file with `create` (fs.protected_regular), and access(2) does not say so.
    match OpenOptions::new().append(true).open(&path) {
        Err(e) if e.kind() == ErrorKind::NotFound => {}
        Ok(file) => {
            close_to_others(&file, &path);
            return Ok(file);
        }
        failed => return failed,
    }
    create_private_dir(dir)?;
    let mut new = OpenOptions::new();
    new.create(true).append(true).mode(0o600).open(path)
}

/// Mode 0600 for a lock file that an older qrun has made. The file stays the same one, so whoever holds it or waits for
/// it goes on doing so. If the mode cannot be changed, as in a sandbox, the lock works all the same.
fn close_to_others(file: &File, path: &Path) {
    let Ok(m) = file.metadata() else { return };
    // Through a link it could be any file of this user.
    let named = fs::symlink_metadata(path).is_ok_and(|l| (l.dev(), l.ino()) == (m.dev(), m.ino()));
    if m.mode() & 0o077 != 0 && named && m.nlink() == 1 && is_own_file(&m) {
        let _ = file.set_permissions(fs::Permissions::from_mode(0o600));
    }
}

/// The lock file, for a command that will need the lock and may write to the folder for the logs. Does not
/// wait for the lock.
pub fn check_lock() -> Result<File> {
    check_socket_path()?;
    owner::check()?;
    // Before the lock file, which can lie in the folder that was moved. It could not be moved back over a new one.
    check_gone()?;
    let file = open_lock().map_err(|e| cannot_lock(&e))?;
    // Whatever else is wrong with it is said when a log is saved.
    check_sandbox(&config::log_dir())?;
    Ok(file)
}

fn cannot_lock(e: &io::Error) -> Error {
    match forbidden() {
        // It says more than a folder that is only read-only.
        Some((Blame::Sandbox, e)) => e,
        _ => Error::no_access("lock", &config::cache_dir().join("lock"), e),
    }
}

pub fn lock() -> Result<Lock> {
    let file = check_lock()?;
    file.lock().map_err(|e| cannot_lock(&e))?;
    let dir = match open_daemon_dir() {
        Err(e) if e.kind() == ErrorKind::NotFound => {
            create_daemon_dir()?;
            open_daemon_dir()
        }
        opened => opened,
    };
    let dir = dir.ok().filter(|dir| loop {
        match dir.lock() {
            Err(e) if e.kind() == ErrorKind::Interrupted => {}
            locked => break locked.is_ok(),
        }
    });
    Ok(Lock {
        _file: Some(file),
        _dir: dir,
    })
}

/// To lock the directory itself needs no file in it, which a sandbox may forbid to create.
fn open_daemon_dir() -> io::Result<File> {
    File::open(config::daemon_dir())
}

/// An error if a sandbox keeps this process from writing to `dir`. Asked before a job is queued whose
/// number or log could not be saved. A folder that is missing is no error.
pub fn check_sandbox(dir: &Path) -> Result<()> {
    let Err(code) = sandbox::access(dir) else {
        return Ok(());
    };
    let e = io::Error::from_raw_os_error(code);
    match sandbox::blame(&e, dir) {
        Blame::Other => Ok(()),
        _ => Err(Error::no_access("write to", dir, &e)),
    }
}

/// The lock for a daemon that ends itself, if nobody holds it.
fn try_lock() -> Option<Lock> {
    let own = config::daemon_dir();
    let is_at_its_path =
        identity(fs::metadata(config::named(&own))) == identity(fs::metadata(&own));
    // Otherwise the lock file at the path is not that of the commands that find this daemon, or it is gone, and must not
    // be made again.
    let file = match is_at_its_path {
        true => Some(open_lock().ok()?),
        false => None,
    };
    if let Some(file) = &file {
        file.try_lock().ok()?;
    }
    let dir = match open_daemon_dir() {
        Ok(dir) => match dir.try_lock() {
            Ok(()) => Some(dir),
            Err(TryLockError::WouldBlock) => return None,
            Err(TryLockError::Error(_)) => None,
        },
        Err(_) => None,
    };
    Some(Lock {
        _file: file,
        _dir: dir,
    })
}

/// See to it that a daemon answers and that all its groups run. Starts one if there is none.
pub fn ready(client: &Client) -> Result<()> {
    match client.probe()? {
        Probe::Answers { paused } if paused.is_empty() => Ok(()),
        _ => ensure(client, &lock()?),
    }
}

/// `ready` for a caller that holds the lock.
pub fn ensure(client: &Client, lock: &Lock) -> Result<()> {
    ensure_for_job(client, lock, true)
}

/// `ensure` for a command that queues a job, and either `waits` for its end or leaves it behind.
pub fn ensure_for_job(client: &Client, _lock: &Lock, waits: bool) -> Result<()> {
    let paused = match client.probe()? {
        Probe::Answers { paused } => paused,
        Probe::Silent(_) => start(client, waits)?,
    };
    // pueue pauses a group that held unfinished jobs when its daemon stopped. qrun never pauses
    // one, so every paused group is such a leftover, whoever started the daemon.
    if paused.is_empty() {
        return Ok(());
    }
    // Its queued jobs start as soon as a group is resumed, so it gets its limit before that. With a
    // bad config file nobody knows the limit. 1 is never too many, and `run` and `submit` report the
    // file.
    let config = Config::load().unwrap_or_default();
    for group in paused {
        client.set_limit(&group, config.limit(&group))?;
        client.resume(&group)?;
    }
    Ok(())
}

/// Start the daemon, wait until it answers, and return its paused groups. Prints what the daemon had to
/// say, also if it has failed after that, because the next one does not say it again.
fn start(client: &Client, waits: bool) -> Result<Vec<String>> {
    create_daemon_dir()?;
    let log = config::daemon_log();
    let log_start = fs::metadata(&log).map_or(0, |m| m.len());
    let paused = launch_and_wait(client, waits, &log, log_start);
    if let Some(note) = last_line(&log, log_start, NOTE) {
        // If it cannot be written, the command still does what it was asked for.
        let _ = out::stderr(format!("qrun: {note}\n"));
    }
    paused
}

/// `start` once the daemon's directory is there. What this daemon logs begins at byte `log_start`.
fn launch_and_wait(
    client: &Client,
    waits: bool,
    log: &Path,
    log_start: u64,
) -> Result<Vec<String>> {
    let definition =
        definition().map_err(|e| Error::daemon(&format!("cannot find this program: {e}")))?;
    let mut launched = false;
    let mut starting = None;
    let mut deadline = Instant::now() + START_LIMIT;
    let mut slow = POLL;
    loop {
        // Asked before the probe: when the daemon has ended because another one was faster, that one
        // answers now.
        let mut ended = launched.then(|| last_error(log, log_start)).flatten();
        if let Some(reason) = starting.as_mut().and_then(Starting::ended) {
            ended = last_error(log, log_start).or(Some(reason));
        }
        let silent = match client.probe()? {
            Probe::Answers { paused } => {
                if starting.is_some() {
                    let line = match sandbox::fate(waits) {
                        Fate::Unsure => Some(sandbox::ends_with_the_sandbox()),
                        _ => launch::ends_with_the_service(),
                    };
                    let _ = line.map(out::stderr);
                }
                return Ok(paused);
            }
            Probe::Silent(silence) => silence,
        };
        if let Some(reason) = ended {
            return Err(Error::daemon(&reason));
        }
        // Something that accepts connections but does not answer is a daemon in trouble: wait for
        // it to answer or to end, never start a second one beside it.
        if !silent.listens && !launched && !alive() {
            // systemd can report the start as failed when the daemon has already ended by itself.
            let failed = |e| Error::daemon(&last_error(log, log_start).unwrap_or(e));
            match launch::launch(&definition, waits).map_err(failed)? {
                Launched::Started(s) => {
                    (launched, starting) = (true, s);
                    // The one before it may have taken most of the time to end.
                    deadline = Instant::now() + START_LIMIT;
                }
                // It holds no lock at the path of its directory: its files are gone, or it is that slow to start.
                Launched::Running(pid) if Instant::now() > deadline => {
                    return Err(unreachable(Some(pid)))
                }
                Launched::Running(_) => {}
            }
        } else if Instant::now() > deadline {
            let secs = START_LIMIT.as_secs();
            let alive = alive();
            let known = holder().filter(|pid| alive && is_known(*pid));
            // It holds its lock, but its socket or its secret is gone. A socket that is there and refuses is that of a
            // daemon that has hung for so long that no more connections fit in its queue (macOS).
            let no_socket = matches!(config::daemon_socket().try_exists(), Ok(false));
            if alive && (no_socket || no_secret()) {
                return Err(unreachable(known));
            }
            let from = known.map_or(String::new(), |pid| format!(" from process {pid}"));
            return Err(Error::daemon(&format!(
                "no answer in {secs}s{from}: {}",
                silent.reason
            )));
        }
        if silent.listens {
            std::thread::sleep(slow);
            slow = (slow * 2).min(SLOW_POLL);
            continue;
        }
        std::thread::sleep(POLL);
    }
}

/// Whether the secret is missing or empty. A daemon takes an empty one for a client that has gone away.
fn no_secret() -> bool {
    match fs::metadata(file("shared_secret")) {
        Ok(m) => m.len() == 0,
        Err(e) => e.kind() == ErrorKind::NotFound,
    }
}

/// For a daemon that lives, and that no command can ask anything. `pid` is its number for whoever reads this, if it is
/// known: `kill` with another one would end something else.
fn unreachable(pid: Option<u32>) -> Error {
    let moved = |pid| Some((pid, lost::moved_to(pid, &config::daemon_dir())?));
    if let Some((pid, now)) = pid.and_then(moved) {
        return moved_away(pid, &now, config::qrun_home().is_some());
    }
    let (who, how) = match pid {
        Some(pid) => (
            format!("process {pid} still runs as the daemon"),
            format!("kill {pid} ends it and its jobs, and the next command starts a new one"),
        ),
        None => (
            "a daemon still runs".into(),
            "it has to be ended where it was started, perhaps in another container: its process is not known here".into(),
        ),
    };
    Error::daemon(&format!(
        "{who}, but cannot be reached: its files may be gone, or it is slow to start (try again; if that does not help, \
         {how})"
    ))
}

/// For a daemon that goes on in its directory, which is at `now`.
fn moved_away(pid: u32, now: &Path, has_home: bool) -> Error {
    // Only then the directory has the name that it needs there.
    let home = now.parent().filter(|_| has_home && now.ends_with("daemon"));
    let there = home.map_or(String::new(), |home| {
        let home = quote(&home.to_string_lossy());
        format!(", or set QRUN_HOME={home} to use its queue there")
    });
    let line = format!(
        "qrun: the daemon is not available: process {pid} still runs as the daemon, but its folder was moved to {}: move \
         it back{there}; kill {pid} ends it and its jobs that run, the queue stays in that folder, and the next command \
         starts a new daemon here with a queue of its own",
        now.display()
    );
    Error {
        code: Error::DAEMON,
        msg: one_line(&line),
    }
}

/// The reason a daemon gave for ending, from what it has logged since byte `from`.
fn last_error(log: &Path, from: u64) -> Option<String> {
    last_line(log, from, "qrun: ")
}

/// The newest line that begins with `start`, without it, of what was logged since byte `from`. In a log
/// that is shorter by now, everything is new: the daemon has started it afresh.
fn last_line(log: &Path, from: u64, start: &str) -> Option<String> {
    let mut file = File::open(log).ok()?;
    if file.metadata().ok()?.len() >= from {
        file.seek(SeekFrom::Start(from)).ok()?;
    }
    let mut new = Vec::new();
    file.read_to_end(&mut new).ok()?;
    String::from_utf8_lossy(&new)
        .lines()
        .rev()
        .find_map(|l| l.strip_prefix(start))
        .map(String::from)
}

/// The queue files that could not be read (`jobs::keep_unreadable`), as a pattern for the shell. `None` if
/// there are none.
pub fn unreadable_queues() -> Option<String> {
    let start = "state.json.unreadable-";
    let mut files = fs::read_dir(config::daemon_dir()).ok()?.flatten();
    let found = files.any(|f| f.file_name().to_string_lossy().starts_with(start));
    found.then(|| format!("{}*", file(start).display()))
}

/// Find out the path of this program, from which it will start a daemon, perhaps hours later. Once the file was
/// replaced, Linux gives the path with ` (deleted)` after it, and nobody can tell that from a name that ends so.
pub fn remember_program() {
    let _ = program();
}

fn program() -> std::result::Result<PathBuf, String> {
    static PROGRAM: OnceLock<std::result::Result<PathBuf, String>> = OnceLock::new();
    let find = || std::env::current_exe().map_err(|e| e.to_string());
    PROGRAM.get_or_init(find).clone()
}

/// How `qrun daemon` is launched, with nothing of the caller in it.
fn definition() -> std::result::Result<Daemon, String> {
    let mut env = vec![
        ("HOME", config::user_home().into_os_string()),
        ("PATH", "/usr/bin:/bin:/usr/sbin:/sbin".into()),
        ("NO_COLOR", "1".into()),
    ];
    // Without links: one that is turned to another folder later must not take the daemon there.
    let direct = |path: PathBuf| lost::canonical(&path).unwrap_or(path).into_os_string();
    if let Some(home) = config::qrun_home() {
        env.push(("QRUN_HOME", direct(home)));
    }
    if cfg!(target_os = "linux") {
        env.push((lost::DAEMON_DIR, direct(config::daemon_dir())));
    }
    if cfg!(target_os = "linux") && config::is_home_of_user() {
        env.push((lost::HOME_OF_USER, "1".into()));
    }
    Ok(Daemon {
        exe: program()?,
        dir: config::daemon_dir(),
        log: config::daemon_log(),
        env,
    })
}

/// Whether a daemon lives, also one that does not answer because it is just stopping.
fn alive() -> bool {
    File::open(file("daemon.lock"))
        .is_ok_and(|f| matches!(f.try_lock(), Err(TryLockError::WouldBlock)))
}

/// The process id of the daemon that holds the lifetime lock, as that daemon knows it.
fn holder() -> Option<u32> {
    fs::read_to_string(file("daemon.lock")).ok()?.parse().ok()
}

/// Whether the number from `holder` means the daemon here too. It does on macOS, which has no containers.
fn is_known(pid: u32) -> bool {
    let dir = || config::daemon_dir().canonicalize();
    cfg!(target_os = "macos") || dir().is_ok_and(|d| lost::is_daemon_for(pid, &d))
}

/// `jobs` is where the jobs record their process groups. Every path is one from the daemon's own directory
/// (`config::enter`), only the jobs have others: they run elsewhere.
fn settings(jobs: &Path) -> Settings {
    let dir = config::daemon_dir();
    let mut s = Settings::default();
    s.shared.pueue_directory = Some(dir.clone());
    s.shared.runtime_directory = Some(dir.clone());
    s.shared.unix_socket_path = Some(config::daemon_socket());
    // Left unset, pueue would apply the aliases of the user's own pueue to our jobs.
    s.shared.alias_file = Some(dir.join("no-aliases"));
    let still = jobs.strip_prefix(".").ok();
    let still = still.and_then(|jobs| Some(lost::way_to_working_dir()?.join(jobs)));
    s.daemon.shell_command = Some(jobs::shell_command(&config::named(jobs), still.as_deref()));
    s
}

/// Take the lock that a daemon holds for as long as it lives. It is what keeps two daemons off one
/// queue: one that is stopping gives up its socket shortly before it ends, and `pueue.pid` can name
/// a process that has nothing to do with qrun.
fn lifetime_lock() -> Result<File> {
    let path = file("daemon.lock");
    let name = config::named(&path);
    let failed = |e| Error::fail(format!("qrun: cannot lock {}: {e}", name.display()));
    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
        .map_err(failed)?;
    let deadline = Instant::now() + HANDOVER_LIMIT;
    loop {
        match file.try_lock() {
            Ok(()) => {
                // For the messages that have to name this process.
                file.set_len(0).map_err(failed)?;
                write!(file, "{}", std::process::id()).map_err(failed)?;
                return Ok(file);
            }
            Err(TryLockError::WouldBlock) if Instant::now() < deadline => {
                std::thread::sleep(POLL);
            }
            Err(TryLockError::WouldBlock) => {
                // Its number is not named: it can live in another container, and so can whoever reads this in the log.
                return Err(Error::fail(format!(
                    "qrun: another daemon is running, perhaps in another container (its process id there is in {})",
                    name.display()
                )));
            }
            Err(TryLockError::Error(e)) => return Err(failed(e)),
        }
    }
}

/// Have pueue make the secret if there is none, or only the beginning of one, which a full disk or a power cut
/// leaves behind. pueue itself keeps whatever is there. Only for the daemon that holds the lifetime lock, and before it
/// has other threads or children, because the umask is that of the whole process.
fn make_secret() -> std::result::Result<(), String> {
    let path = file("shared_secret");
    match fs::symlink_metadata(&path) {
        Ok(m) if is_own_file(&m) && m.len() < SECRET_LEN => {
            fs::remove_file(&path)
                .map_err(|e| format!("{}: {e}", config::named(&path).display()))?;
        }
        Err(e) if e.kind() == ErrorKind::NotFound => {}
        // Whole, or not a file that qrun has made. If it is of no use, pueue says why.
        _ => return Ok(()),
    }
    // pueue would let the group read it.
    // SAFETY: umask has no preconditions and cannot fail.
    let usual = unsafe { libc::umask(0o077) };
    let made = init_shared_secret(&path);
    // SAFETY: as above.
    unsafe { libc::umask(usual) };
    made.map_err(|e| {
        let _ = fs::remove_file(&path);
        e.to_string()
    })
}

/// Empty a `daemon.log` that is too large. Only the daemon that holds the lifetime lock may do that: no
/// command can be sure that none is alive. What starts it opens the log to append, so it goes on at the
/// new end.
fn start_log_afresh() {
    let log = config::daemon_log();
    if fs::metadata(&log).is_ok_and(|m| m.len() > LOG_LIMIT) {
        // If it fails, the log only gets longer.
        let _ = OpenOptions::new().write(true).truncate(true).open(&log);
    }
}

/// Jobs inherit the daemon's limit on open files, and launchd's default is 256. macOS never lets a
/// process open more than `kern.maxfilesperproc`, whatever its own limit says.
#[cfg(target_os = "macos")]
fn raise_open_files_limit() {
    let mut most: libc::c_int = 0;
    let mut size = std::mem::size_of_val(&most);
    let mut limit = libc::rlimit {
        rlim_cur: 0,
        rlim_max: 0,
    };
    // SAFETY: the pointers are to locals of the size the calls expect. A call that fails leaves the
    // limit as it was.
    unsafe {
        let name = c"kern.maxfilesperproc".as_ptr();
        let most_ptr = (&raw mut most).cast();
        if libc::sysctlbyname(name, most_ptr, &mut size, std::ptr::null_mut(), 0) != 0
            || libc::getrlimit(libc::RLIMIT_NOFILE, &mut limit) != 0
        {
            return;
        }
        let most = limit.rlim_max.min(most as libc::rlim_t);
        if limit.rlim_cur < most {
            limit.rlim_cur = most;
            libc::setrlimit(libc::RLIMIT_NOFILE, &limit);
        }
    }
}

/// Which file this is, whatever its path.
fn identity(file: io::Result<fs::Metadata>) -> Option<(u64, u64)> {
    file.ok().map(|m| (m.dev(), m.ino()))
}

/// Whether this daemon, which holds the lifetime lock `own`, answers and has only finished tasks.
/// Those are in the queue file, and the next daemon still has them.
fn idle(client: &Client, own: (u64, u64)) -> bool {
    let tasks = client.status();
    tasks.is_ok_and(|tasks| tasks.iter().all(|t| t.state.is_done()))
        // When its files were deleted, another daemon may have answered in the same directory.
        // Asked after the answer, because that daemon has made its lock file before its socket.
        && identity(fs::metadata(file("daemon.lock"))) == Some(own)
}

/// The file in which the daemon notes on macOS whether it is in the login session of the user, for the commands: to ask
/// launchd takes them longer than all else they do. It holds the daemon's process id, so that of an older one does not count.
const SESSION: &str = "session";

fn note_session(pid: u32, outside: bool) {
    let word = if outside { "outside" } else { "inside" };
    // Without it, the commands ask launchd.
    let _ = fs::write(file(SESSION), format!("{pid} {word}"));
}

/// Whether the daemon `pid` is outside the login session, by the text of that file.
fn noted_session(text: &str, pid: u32) -> Option<bool> {
    match text.split_once(' ')? {
        (of, _) if of.parse() != Ok(pid) => None,
        (_, "outside") => Some(true),
        (_, "inside") => Some(false),
        _ => None,
    }
}

/// A line for whoever has queued a job, if the user is logged in on this Mac and the daemon runs outside of that
/// session, where jobs have no keychain. Otherwise empty.
pub fn outside_login() -> String {
    if !cfg!(target_os = "macos") {
        return String::new();
    }
    let Some(pid) = holder() else {
        return String::new();
    };
    let noted = fs::read_to_string(file(SESSION));
    let noted = noted.ok().and_then(|text| noted_session(&text, pid));
    let (outside, limit) = match noted {
        Some(outside) => (outside, OUTSIDE_LIMIT),
        // The daemon of an older qrun.
        None => match launch::runs_outside_login(&config::daemon_dir(), pid) {
            Some(true) => (true, IDLE_LIMIT),
            Some(false) => {
                note_session(pid, false);
                (false, IDLE_LIMIT)
            }
            None => return String::new(),
        },
    };
    match can_move_inside(outside, launch::is_logged_in) {
        true => outside_line(limit),
        false => String::new(),
    }
}

/// Whether there is a login session that the daemon should be in and is not. Without one, as over SSH only, it is where
/// it belongs.
fn can_move_inside(outside: bool, logged_in: impl FnOnce() -> bool) -> bool {
    outside && logged_in()
}

fn outside_line(limit: Duration) -> String {
    let limit = match limit.as_secs() {
        secs if secs < 60 => format!("{secs} seconds"),
        secs => format!("{} minutes", secs / 60),
    };
    format!(
        "qrun: jobs cannot use your login session (the keychain, dialogs), because the daemon was started outside it; \
         once no job has run or waited for {limit}, the next qrun command outside a sandbox starts it inside\n"
    )
}

/// See to it that this daemon ends, as on SIGTERM, once it has been idle for `IDLE_LIMIT`. `lock` is
/// its lifetime lock.
///
/// One that runs `outside` the login session of a user who is logged in ends at the second look that finds it idle: the
/// next command starts it inside ([decision](../docs/decisions/2026-12-30-a-daemon-outside-the-login-session-ends-sooner.md)).
fn end_when_idle(lock: &File, outside: bool) {
    // Without it nobody can tell whose answer it is. Then the daemon stays.
    let Some(own) = identity(lock.metadata()) else {
        return;
    };
    // The tests put a shorter limit in this file, in milliseconds.
    let limit = fs::read_to_string(file("idle-ms")).ok();
    let limit = limit.and_then(|ms| ms.trim().parse().ok());
    let limit = limit.map_or(IDLE_LIMIT, Duration::from_millis);
    let pause = (limit / 60).max(POLL);
    // Changes with every job, also with one that came and went between two looks.
    let newest = || fs::read_to_string(config::last_id()).ok();
    let mut seen = newest();
    // The first of the looks in a row that found it idle. Not the last one that found a job: that job can have ended
    // much later.
    let mut since: Option<Instant> = None;
    std::thread::spawn(move || {
        let client = Client::new();
        loop {
            std::thread::sleep(pause);
            let now = newest();
            if !idle(&client, own) {
                (seen, since) = (now, None);
                continue;
            }
            let Some(first) = since.filter(|_| now == seen) else {
                (seen, since) = (now, Some(Instant::now()));
                continue;
            };
            let idle_for = first.elapsed();
            if idle_for < limit
                && !(idle_for >= pause && can_move_inside(outside, launch::is_logged_in))
            {
                continue;
            }
            // Whoever queues a job holds this lock. So none can come between the last look and the
            // end of this process, which gives the lock back.
            let Some(_lock) = try_lock() else { continue };
            if newest() == seen && idle(&client, own) {
                // SAFETY: neither call has preconditions.
                unsafe { libc::kill(libc::getpid(), libc::SIGTERM) };
                // Commands wait for the lock without a limit, so the end must not hang.
                std::thread::sleep(HANDOVER_LIMIT);
                std::process::exit(1);
            }
        }
    });
}

/// `qrun detach-daemon`: be the parent of a detached daemon while it starts.
pub fn detach() -> Result<i32> {
    let definition = definition().map_err(|e| Error::fail(format!("qrun: {e}")))?;
    Ok(launch::detach_daemon(&definition))
}

/// `qrun daemon`: run pueue's daemon in this process until SIGTERM, which ends the process, or until
/// it has been idle for long.
///
/// It works in its directory and names all files from there, so it never writes into another folder that takes the place
/// of this one ([decision](../docs/decisions/2026-12-30-a-daemon-stays-in-its-own-folder.md)).
pub fn run() -> Result<i32> {
    let failed = |what: &str, e: String| {
        // pueue names the files as it was told to.
        let e = e.replace(
            "\"./",
            &format!("\"{}/", config::named(Path::new(".")).display()),
        );
        let e = one_line(&e);
        Error::fail(format!("qrun: {what}: {e}"))
    };
    let dir = match std::env::var_os(lost::DAEMON_DIR) {
        // Whoever started this daemon has made it.
        Some(dir) => PathBuf::from(dir),
        None => {
            let dir = config::daemon_dir();
            create_private_dir(&dir)
                .map_err(|e| failed("cannot create the directory", e.to_string()))?;
            lost::canonical(&dir).unwrap_or(dir)
        }
    };
    // Somebody else can have been faster.
    owner::check()?;
    config::enter(&dir)
        .map_err(|e| failed(&format!("cannot use {}", dir.display()), e.to_string()))?;
    let dir = config::daemon_dir();
    let lock = lifetime_lock()?;
    start_log_afresh();
    #[cfg(target_os = "macos")]
    raise_open_files_limit();
    // Before pueue starts, because pueue takes these jobs for dead and starts the next ones.
    let killed = file("pueue.pid").exists();
    let jobs = jobs::take_over(&dir, killed).map_err(|e| Error::fail(format!("qrun: {e}")))?;
    let state_file = file("state.json");
    let kept = jobs::keep_unreadable(&state_file).map_err(|e| {
        let name = config::named(&state_file);
        let what = format!("cannot rename the unreadable {}", name.display());
        failed(&what, e.to_string())
    })?;
    if let Some(kept) = kept {
        let kept = config::named(&kept);
        let kept = kept.display();
        let _ = out::stderr(format!(
            "{NOTE}the queue could not be read and is empty now; the old file is kept as {kept}\n"
        ));
    }
    // Left by a daemon that was killed. pueue refuses to start if any process has this id by now.
    let _ = fs::remove_file(file("pueue.pid"));
    make_secret().map_err(|e| failed("cannot make the daemon's secret", e))?;
    jobs::keep_tidy(jobs.clone());
    let outside = launch::is_outside_login();
    if cfg!(target_os = "macos") {
        note_session(std::process::id(), outside);
    }
    end_when_idle(&lock, outside);

    let config = config::daemon_config();
    settings(&jobs)
        .save(&Some(config.clone()))
        .map_err(|e| failed("cannot write the daemon's config", e.to_string()))?;
    results::follow_log(&jobs, &state_file).map_err(|e| failed("cannot log", e.to_string()))?;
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

    #[test]
    fn a_file_of_another_user_is_not_our_own() {
        // SAFETY: geteuid has no preconditions and cannot fail.
        let root = unsafe { libc::geteuid() } == 0;
        assert_eq!(is_own_file(&fs::metadata("/etc/passwd").unwrap()), root);
        let own = std::env::current_exe().unwrap();
        assert!(is_own_file(&fs::metadata(&own).unwrap()));
        assert!(!is_own_file(&fs::metadata(own.parent().unwrap()).unwrap()));
    }

    #[test]
    fn a_new_directory_is_private_and_an_existing_one_keeps_its_mode() {
        let base = std::env::temp_dir().join(format!("qrun-unit-dir-{}", std::process::id()));
        let mode = |p: &Path| fs::metadata(p).unwrap().permissions().mode() & 0o777;
        let new = base.join("a/daemon");
        create_private_dir(&new).unwrap();
        let created = mode(&new);
        fs::set_permissions(&new, fs::Permissions::from_mode(0o750)).unwrap();
        create_private_dir(&new).unwrap();
        let kept = mode(&new);
        let taken = base.join("file");
        fs::write(&taken, "").unwrap();
        let not_a_dir = create_private_dir(&taken);
        // macOS does not say that this one exists, but that it is a directory.
        let root = create_private_dir(Path::new("/"));
        let _ = fs::remove_dir_all(&base);

        assert_eq!(created, 0o700);
        assert_eq!(kept, 0o750);
        assert!(not_a_dir.is_err());
        assert!(root.is_ok(), "{root:?}");
    }

    #[test]
    fn a_lock_is_for_this_user_only_and_stays_the_same_file() {
        let base = std::env::temp_dir().join(format!("qrun-unit-lock-{}", std::process::id()));
        let mode = |p: &Path| fs::metadata(p).unwrap().permissions().mode() & 0o777;
        let open_to_all = |p: &Path| {
            fs::write(p, "").unwrap();
            fs::set_permissions(p, fs::Permissions::from_mode(0o644)).unwrap();
        };
        let dir = base.join(".cache/qrun");
        let lock = dir.join("lock");
        open_lock_in(&dir).unwrap();
        let new = (mode(&dir), mode(&lock));

        // As an older qrun leaves them, which holds the lock just now.
        fs::set_permissions(&dir, fs::Permissions::from_mode(0o755)).unwrap();
        open_to_all(&lock);
        let older = OpenOptions::new().append(true).open(&lock).unwrap();
        older.lock().unwrap();
        let ours = open_lock_in(&dir).unwrap();
        let old = (mode(&dir), mode(&lock));
        let held = matches!(ours.try_lock(), Err(TryLockError::WouldBlock));
        let same = older.metadata().unwrap().ino() == fs::metadata(&lock).unwrap().ino();

        // A file of this user that only a link in the folder leads to.
        let other = base.join("other");
        open_to_all(&other);
        fs::remove_file(&lock).unwrap();
        std::os::unix::fs::symlink(&other, &lock).unwrap();
        open_lock_in(&dir).unwrap();
        let linked = mode(&other);
        fs::remove_file(&lock).unwrap();
        fs::hard_link(&other, &lock).unwrap();
        open_lock_in(&dir).unwrap();
        let hard_linked = mode(&other);
        let _ = fs::remove_dir_all(&base);

        assert_eq!(new, (0o700, 0o600));
        assert_eq!(old, (0o755, 0o600));
        assert!(held && same, "held {held}, the same file {same}");
        assert_eq!((linked, hard_linked), (0o644, 0o644));
    }

    #[test]
    fn last_error_is_the_newest_qrun_line_of_this_start() {
        let log = std::env::temp_dir().join(format!("qrun-unit-log-{}", std::process::id()));
        let old = "qrun: old\n";
        let text = format!("{old}INFO x\nqrun: new one\n{NOTE}kept\nnote\n");
        fs::write(&log, text).unwrap();
        let this = last_error(&log, old.len() as u64);
        let note = last_line(&log, old.len() as u64, NOTE);
        fs::write(&log, format!("{old}INFO x\n")).unwrap();
        let none = last_error(&log, old.len() as u64);
        fs::write(&log, "qrun: a\n").unwrap();
        let afresh = last_error(&log, 1000);
        let _ = fs::remove_file(&log);

        assert_eq!(this.as_deref(), Some("new one"));
        assert_eq!(note.as_deref(), Some("kept"));
        assert_eq!(none, None);
        assert_eq!(afresh.as_deref(), Some("a"));
    }

    #[test]
    fn a_note_on_the_session_counts_only_for_its_daemon() {
        assert_eq!(noted_session("12 outside", 12), Some(true));
        assert_eq!(noted_session("12 inside", 12), Some(false));
        for text in ["12 outside", "", "1", "1 ", "1 out", "x inside"] {
            assert_eq!(noted_session(text, 1), None, "{text}");
        }
    }

    #[test]
    fn only_a_daemon_outside_a_session_that_is_there_moves() {
        assert!(can_move_inside(true, || true));
        assert!(!can_move_inside(true, || false));
        // launchd is not asked.
        assert!(!can_move_inside(false, || unreachable!()));
    }

    #[test]
    fn the_line_on_the_session_says_how_long_the_daemon_stays() {
        for (limit, time) in [
            (OUTSIDE_LIMIT, " 20 seconds,"),
            (IDLE_LIMIT, " 10 minutes,"),
        ] {
            let line = outside_line(limit);
            assert!(line.contains(time), "{line}");
            assert_eq!(line.find('\n'), Some(line.len() - 1), "{line}");
        }
    }

    #[test]
    fn every_path_of_the_daemon_is_in_its_directory() {
        let dir = config::daemon_dir();
        let s = settings(&dir).shared;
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
