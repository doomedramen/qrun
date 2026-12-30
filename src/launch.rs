//! Launching the daemon through the operating system, so that it takes on neither the priority nor
//! the sandbox of the command that needs it.
use crate::lost;
use crate::owner;
use crate::sandbox::{self, Blame, Fate};
use std::env;
use std::ffi::{OsStr, OsString};
use std::fs::{self, OpenOptions};
use std::io::{self, Read, Write};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

/// What the label of every daemon of qrun begins with, for launchd.
const LABEL: &str = "dev.qrun.daemon.";

/// What follows the label of a definition that is loaded only to see whether launchd takes it.
const TRIAL: &str = ".trial";

/// How long a program may take to say its version.
const VERSION_LIMIT: Duration = Duration::from_secs(5);

/// How long systemd may take to say whether it can start the daemon. Without a limit, `systemctl` waits for 90 seconds
/// for a user manager that hangs, and the caller holds the lock.
const SYSTEMD_LIMIT: Duration = Duration::from_secs(10);

/// How long launchd may take to answer a question that no start depends on.
const LAUNCHD_LIMIT: Duration = Duration::from_secs(5);

/// The daemon to launch: a program, and what it needs to know.
pub struct Daemon {
    pub exe: PathBuf,
    /// Its directory, which has to exist.
    pub dir: PathBuf,
    /// The file that takes its stdout and stderr.
    pub log: PathBuf,
    /// Its whole environment, as far as qrun has a say in it.
    pub env: Vec<(&'static str, OsString)>,
}

pub enum Launched {
    /// It was started. A plain process can be watched for as long as it starts.
    Started(Option<Starting>),
    /// Nothing was done: this process still runs as the daemon.
    Running(u32),
}

#[derive(Debug, PartialEq)]
enum Way {
    Launchd,
    /// By the user manager. The folder is the `XDG_RUNTIME_DIR` that leads to it, if the caller's variables do not.
    Systemd(Option<PathBuf>),
    Detached,
    /// A detached daemon would be killed with the command that starts it. The line for the user.
    Nowhere(String),
}

fn way(
    macos: bool,
    user_manager: impl FnOnce() -> Option<Option<PathBuf>>,
    killed: impl FnOnce() -> Option<String>,
) -> Way {
    if macos {
        Way::Launchd
    } else if let Some(folder) = user_manager() {
        Way::Systemd(folder)
    } else if let Some(reason) = killed() {
        Way::Nowhere(reason)
    } else {
        Way::Detached
    }
}

/// Only `submit` leaves a job behind.
const PROCESS_1: &str =
    "qrun submit is process 1 of a container or sandbox here, so a daemon started now would be killed when \
     this command ends, and the job with it; use qrun run, which waits for the job";

/// Launch the daemon, unless the system still runs it. The caller sees to it that this happens once
/// at a time. `waits` is that of `sandbox::fate`.
pub fn launch(daemon: &Daemon, waits: bool) -> Result<Launched, String> {
    let macos = cfg!(target_os = "macos");
    // launchd knows its process itself.
    if let Some(pid) = (!macos).then(|| lost::daemon(&daemon.dir)).flatten() {
        return Ok(Launched::Running(pid));
    }
    if !macos && !is_this_program(&daemon.exe) {
        check_program(&daemon.exe)?;
    }
    let killed = || match sandbox::fate(waits) {
        Fate::Killed => Some(sandbox::explain(
            "a daemon started here would be killed when this command ends, and its jobs with it",
            Blame::Sandbox,
        )),
        Fate::KilledWithProcess1 => Some(PROCESS_1.to_string()),
        Fate::Unsure | Fate::LivesOn => None,
    };
    match way(macos, user_manager, killed) {
        Way::Launchd => launchd(daemon),
        Way::Systemd(folder) => {
            let folder = folder.map(|f| (RUNTIME_DIR, f));
            output(
                Command::new("systemd-run")
                    .args(systemd_args(daemon))
                    .envs(folder),
            )
            .map(|_| Launched::Started(None))
            .map_err(|e| format!("systemd does not start it: {e}"))
        }
        Way::Detached => detached(daemon)
            .map(|starting| Launched::Started(Some(starting)))
            .map_err(|e| format!("cannot start it: {e}")),
        Way::Nowhere(reason) => Err(reason),
    }
}

/// The process that the system still runs as the daemon for `dir`, also if that directory is gone. This only looks.
pub fn running(dir: &Path) -> Option<u32> {
    if !cfg!(target_os = "macos") {
        return lost::daemon(dir);
    }
    let label = label(&lost::canonical(dir)?);
    // SAFETY: getuid has no preconditions and cannot fail.
    let domains = domains(unsafe { libc::getuid() }, true);
    domains
        .iter()
        .find_map(|domain| pid(&launchctl(&["print", &format!("{domain}/{label}")]).ok()?))
}

/// Whether this process and what it starts are outside the graphical login session of the user, and so without the
/// keychain and dialogs. Only on macOS. False if it cannot be told.
pub fn is_outside_login() -> bool {
    cfg!(target_os = "macos")
        && ask_launchctl(&["managername"]).is_some_and(|name| name.trim() == "Background")
}

/// Whether launchd runs process `pid` as the daemon for `dir` outside the login session. `None` if it gives no answer,
/// or runs another process there.
pub fn runs_outside_login(dir: &Path, of: u32) -> Option<bool> {
    // SAFETY: getuid has no preconditions and cannot fail.
    let targets = targets(unsafe { libc::getuid() }, true, &label(dir));
    let runs = |target: &str| ask_launchctl(&["print", target]).and_then(|p| pid(&p)) == Some(of);
    let [inside, outside] = &targets;
    match runs(outside) {
        true => Some(true),
        false => runs(inside).then_some(false),
    }
}

/// Whether the user is logged in graphically, on macOS. That can be in a session that is not on the screen now.
pub fn is_logged_in() -> bool {
    // SAFETY: getuid has no preconditions and cannot fail.
    let gui = format!("gui/{}", unsafe { libc::getuid() });
    cfg!(target_os = "macos") && ask_launchctl(&["print", &gui]).is_some()
}

fn ask_launchctl(args: &[&str]) -> Option<String> {
    let end = Instant::now() + LAUNCHD_LIMIT;
    ask(Command::new("/bin/launchctl").args(args), end)
}

/// Whether the file at `exe` is still the one that this process runs. Only on Linux.
fn is_this_program(exe: &Path) -> bool {
    let identity = |path: &Path| fs::metadata(path).ok().map(|m| (m.dev(), m.ino()));
    // This link leads to the file itself, also when its path is gone.
    let own = identity(Path::new("/proc/self/exe"));
    own.is_some() && own == identity(exe)
}

/// An error if the file that has taken the place of this program is not a qrun, of whatever version: as a daemon it
/// could do anything.
fn check_program(exe: &Path) -> Result<(), String> {
    let since = "it was replaced or removed since this command began";
    let mut child = Command::new(exe)
        .arg("--version")
        .current_dir("/")
        .env_clear()
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("cannot start {}: {e}; {since}", exe.display()))?;
    let pid = child.id();
    let (done, answer) = mpsc::channel();
    std::thread::spawn(move || {
        let mut start = [0; 5];
        let read = child.stdout.take().map(|mut o| o.read_exact(&mut start));
        let _ = child.wait();
        done.send(matches!(read, Some(Ok(()))) && start == *b"qrun ")
    });
    match answer.recv_timeout(VERSION_LIMIT) {
        Ok(true) => return Ok(()),
        Ok(false) => {}
        // SAFETY: kill takes no pointers. The process is our child, and the thread still waits for it.
        Err(_) => unsafe {
            libc::kill(pid as libc::pid_t, libc::SIGKILL);
        },
    }
    Err(format!(
        "{} does not answer as qrun; {since}",
        exe.display()
    ))
}

/// What a command prints, or the first line of its error.
fn output(cmd: &mut Command) -> Result<String, String> {
    let o = cmd
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("{}: {e}", cmd.get_program().to_string_lossy()))?;
    if o.status.success() {
        return Ok(String::from_utf8_lossy(&o.stdout).into_owned());
    }
    let err = String::from_utf8_lossy(&o.stderr);
    Err(err.lines().next().unwrap_or("no reason given").to_string())
}

fn launchctl(args: &[&str]) -> Result<String, String> {
    output(Command::new("/bin/launchctl").args(args))
}

/// The launchd label of the daemon in `dir`. Every qrun binary has to find the same one, so the hash
/// (FNV-1a) must never change.
pub fn label(dir: &Path) -> String {
    let dir = fs::canonicalize(dir).unwrap_or_else(|_| dir.to_path_buf());
    let hash = dir
        .as_os_str()
        .as_bytes()
        .iter()
        .fold(0xcbf2_9ce4_8422_2325_u64, |h, b| {
            (h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3)
        });
    format!("{LABEL}{hash:016x}")
}

/// launchd's domains of a user: the one to launch in, and the other one. `gui` exists only while the
/// user is logged in graphically.
fn domains(uid: u32, gui_exists: bool) -> [String; 2] {
    let (gui, user) = (format!("gui/{uid}"), format!("user/{uid}"));
    if gui_exists {
        [gui, user]
    } else {
        [user, gui]
    }
}

/// What launchd calls the daemon with this label in each of `domains`.
fn targets(uid: u32, gui_exists: bool, label: &str) -> [String; 2] {
    domains(uid, gui_exists).map(|domain| format!("{domain}/{label}"))
}

/// The process of a job, from what `launchctl print` says about it.
fn pid(print: &str) -> Option<u32> {
    print
        .lines()
        .find_map(|l| l.trim().strip_prefix("pid = ")?.parse().ok())
}

/// Whether this names a job of qrun in a domain of a user, and not the domain itself.
fn is_job(target: &str) -> bool {
    let mut parts = target.splitn(3, '/');
    let in_domain = matches!(parts.next(), Some("gui" | "user"))
        && parts.next().is_some_and(|uid| uid.parse::<u32>().is_ok());
    let hash = parts.next().and_then(|label| label.strip_prefix(LABEL));
    let hash = hash.map(|h| h.strip_suffix(TRIAL).unwrap_or(h));
    in_domain && hash.is_some_and(|h| !h.is_empty() && h.bytes().all(|b| b.is_ascii_hexdigit()))
}

/// Have launchd forget a job of qrun. One that it does not know is forgotten already: something else can
/// have unloaded it since it was seen. Without a label, `bootout` would end the login session of the user.
pub fn unload(target: &str) -> Result<(), String> {
    if !is_job(target) {
        return Err(format!("{target:?} is not a job of qrun"));
    }
    match launchctl(&["bootout", target]) {
        Err(e) if !e.ends_with(": 3: No such process") => Err(e),
        _ => Ok(()),
    }
}

/// Write a definition to `file` and have launchd load it.
fn load(domain: &str, file: &Path, definition: &str) -> Result<(), String> {
    let removed = match fs::remove_file(file) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    };
    // launchd refuses a file that others can write to.
    let mut options = OpenOptions::new();
    options.create_new(true).write(true).mode(0o600);
    removed
        .and_then(|()| options.open(file))
        .and_then(|mut f| f.write_all(definition.as_bytes()))
        .map_err(|e| {
            let reason = format!("cannot write {}: {e}", file.display());
            sandbox::explain(&reason, sandbox::blame(&e, file))
        })?;
    launchctl(&["bootstrap", domain, &file.to_string_lossy()]).map_err(|e| {
        let no_owners = owner::keeps_launchd_out(file);
        let _ = fs::remove_file(file);
        if no_owners {
            return format!(
                "launchd refuses to start the daemon ({e}), because the disk that holds {} ignores who owns a file; \
                 set QRUN_HOME to a folder on the startup disk",
                file.parent().unwrap_or(file).display()
            );
        }
        let blame = match sandbox::sandboxed() {
            Some(false) => Blame::Other,
            _ => Blame::Sandbox,
        };
        sandbox::explain(&format!("launchd refuses to start the daemon ({e})"), blame)
    })?;
    Ok(())
}

/// Whether launchd takes this daemon's definition from this process. It is loaded under another
/// label, does not start anything, and is unloaded again.
fn try_load(domain: &str, daemon: &Daemon, label: &str) -> Result<(), String> {
    let label = format!("{label}{TRIAL}");
    let target = format!("{domain}/{label}");
    let definition = definition(daemon, &label, false)?;
    let file = daemon.dir.join("launchd.trial.plist");
    // Left by a command that was killed at this point. launchd would refuse a second one.
    let _ = unload(&target);
    load(domain, &file, &definition)?;
    let _ = unload(&target);
    let _ = fs::remove_file(&file);
    Ok(())
}

/// A job stays loaded in launchd after its process has ended. `launchd.plist` holds the definition
/// that is loaded. That one is given up only after launchd has shown that it takes the new one: a
/// caller inside a sandbox may unload a definition, but not load one.
fn launchd(daemon: &Daemon) -> Result<Launched, String> {
    // SAFETY: getuid has no preconditions and cannot fail.
    let uid = unsafe { libc::getuid() };
    let gui_exists = launchctl(&["print", &format!("gui/{uid}")]).is_ok();
    let [domain, _] = domains(uid, gui_exists);
    let label = label(&daemon.dir);
    let [target, other_target] = targets(uid, gui_exists, &label);
    let loaded = launchctl(&["print", &target]).ok();
    let other_loaded = launchctl(&["print", &other_target]).ok();
    if let Some(pid) = [&loaded, &other_loaded]
        .into_iter()
        .flatten()
        .find_map(|p| pid(p))
    {
        return Ok(Launched::Running(pid));
    }

    let definition = definition(daemon, &label, true)?;
    let file = daemon.dir.join("launchd.plist");
    // launchd allows this to a caller inside a sandbox, which may not load a definition.
    let start_loaded = |target: &str| {
        fs::read_to_string(&file).is_ok_and(|f| f == definition)
            && launchctl(&["kickstart", target]).is_ok()
    };
    if loaded.is_some() && start_loaded(&target) {
        return Ok(Launched::Started(None));
    }
    if loaded.is_some() || other_loaded.is_some() {
        if let Err(e) = try_load(&domain, daemon, &label) {
            // Better in the other domain than nowhere: most jobs need nothing of the login session.
            return match other_loaded.is_some() && start_loaded(&other_target) {
                true => Ok(Launched::Started(None)),
                false => Err(e),
            };
        }
    }
    for (target, loaded) in [(&target, loaded), (&other_target, other_loaded)] {
        if loaded.is_some() {
            unload(target).map_err(|e| format!("launchd keeps an old definition of it: {e}"))?;
        }
    }
    load(&domain, &file, &definition)?;
    Ok(Launched::Started(None))
}

/// The daemon's launchd definition. With `start`, launchd starts the daemon when it loads it.
/// - `ProcessType`: without it launchd throttles the daemon and all its jobs.
/// - `ThrottleInterval`: launchd would wait up to 10 seconds before it starts the daemon again.
/// - `LimitLoadToSessionType`: the domain `user/UID` takes only what names `Background`.
fn definition(daemon: &Daemon, label: &str, start: bool) -> Result<String, String> {
    let string = |s: &OsStr| {
        let s = s
            .to_str()
            .ok_or_else(|| format!("launchd takes no path that is not UTF-8: {s:?}"))?;
        let s = s.replace('&', "&amp;").replace('<', "&lt;");
        Ok::<_, String>(format!("<string>{}</string>", s.replace('>', "&gt;")))
    };
    let exe = string(daemon.exe.as_os_str())?;
    let log = string(daemon.log.as_os_str())?;
    let mut env = String::new();
    for (key, value) in &daemon.env {
        env += &format!("<key>{key}</key>{}\n", string(value)?);
    }
    Ok(format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
<key>Label</key><string>{label}</string>
<key>ProgramArguments</key><array>{exe}<string>daemon</string></array>
<key>EnvironmentVariables</key><dict>
{env}</dict>
<key>StandardOutPath</key>{log}
<key>StandardErrorPath</key>{log}
<key>ProcessType</key><string>Interactive</string>
<key>ThrottleInterval</key><integer>1</integer>
<key>LimitLoadToSessionType</key><array><string>Aqua</string><string>Background</string></array>
<key>RunAtLoad</key><{start}/>
</dict>
</plist>
"#
    ))
}

/// What a program prints that only asks something. `None` if it fails, or has not answered by `end`.
fn ask(cmd: &mut Command, end: Instant) -> Option<String> {
    let mut child = cmd
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let pid = child.id();
    let (done, answer) = mpsc::channel();
    std::thread::spawn(move || {
        let mut text = String::new();
        let read = child.stdout.take().map(|mut o| o.read_to_string(&mut text));
        let good = child.wait().is_ok_and(|s| s.success()) && matches!(read, Some(Ok(_)));
        done.send(good.then_some(text))
    });
    match answer.recv_timeout(end.saturating_duration_since(Instant::now())) {
        Ok(text) => text,
        Err(_) => {
            // SAFETY: kill takes no pointers. The process is our child, and the thread still waits for it.
            unsafe { libc::kill(pid as libc::pid_t, libc::SIGKILL) };
            None
        }
    }
}

/// The variable that names the user's folder in `RUNTIME_DIRS`. `systemctl --user` finds the user manager by it.
const RUNTIME_DIR: &str = "XDG_RUNTIME_DIR";
const RUNTIME_DIRS: &str = "/run/user";

/// The systemd user manager, if one runs and can be reached. The folder is that of `Way::Systemd`.
///
/// A system service, cron and `sudo -u` do not set the variable. A daemon that stays in such a service is killed with it.
/// But a user manager ends with the user's last session, which a detached daemon may outlive. So one that the caller
/// does not name counts only if the user has lingering enabled, and if jobs find the same files under it as here. Nor is
/// it looked for in a sandbox, which may have taken the variable away on purpose.
fn user_manager() -> Option<Option<PathBuf>> {
    let end = Instant::now() + SYSTEMD_LIMIT;
    let answers = |folder: Option<&Path>| {
        let mut systemctl = Command::new("systemctl");
        systemctl.args(["--user", "show", "--property=Version"]);
        systemctl.envs(folder.map(|f| (RUNTIME_DIR, f)));
        ask(&mut systemctl, end).is_some_and(|version| !version.trim().is_empty())
    };
    if answers(None) {
        return Some(None);
    }
    // SAFETY: getuid has no preconditions and cannot fail.
    let uid = unsafe { libc::getuid() };
    let folder = unnamed_folder(env::var_os(RUNTIME_DIR), Path::new(RUNTIME_DIRS), uid)?;
    let found = sandbox::fate(false) == Fate::LivesOn
        && lingers(uid, end)
        && has_the_same_files(uid, end)
        && answers(Some(&folder));
    found.then_some(Some(folder))
}

/// The user's folder in `folders`, if the caller's variable does not name one.
fn unnamed_folder(named: Option<OsString>, folders: &Path, uid: u32) -> Option<PathBuf> {
    if named.is_some() {
        return None;
    }
    let folder = folders.join(uid.to_string());
    let is_own = fs::symlink_metadata(&folder).is_ok_and(|m| m.is_dir() && m.uid() == uid);
    is_own.then_some(folder)
}

/// Whether the user manager goes on when the user has no session (`loginctl enable-linger`).
fn lingers(uid: u32, end: Instant) -> bool {
    let mut loginctl = Command::new("loginctl");
    loginctl.args(["show-user", &uid.to_string(), "--property=Linger"]);
    ask(&mut loginctl, end).is_some_and(|answer| answer.trim() == "Linger=yes")
}

/// Whether the user manager is in the mount namespace of this process. One that does not run is taken to be in that of
/// process 1. A service can have its own, as with `PrivateTmp=yes`: a job from there may not find its folder elsewhere.
fn has_the_same_files(uid: u32, end: Instant) -> bool {
    let mut systemctl = Command::new("systemctl");
    systemctl.args(["show", "--property=MainPID", "--"]);
    systemctl.arg(format!("user@{uid}.service"));
    let Some(manager) = ask(&mut systemctl, end).and_then(|answer| main_pid(&answer)) else {
        return false;
    };
    let root = |process: &str| {
        let mounts = fs::read_to_string(format!("/proc/{process}/mountinfo")).ok()?;
        root_mount(&mounts).map(str::to_string)
    };
    let own = root("self");
    own.is_some() && own == root(&manager.max(1).to_string())
}

/// The process of a service, by what `systemctl show` says. 0 if it does not run.
fn main_pid(show: &str) -> Option<u32> {
    show.trim().strip_prefix("MainPID=")?.parse().ok()
}

/// The number of the mount at `/`, by a `/proc/PID/mountinfo`. No two mount namespaces share a mount, so it tells them
/// apart. The link `/proc/PID/ns/mnt` would too, but a user may not read that of the user manager, which systemd gives
/// a capability (`CAP_WAKE_ALARM`, seen with systemd 255).
fn root_mount(mountinfo: &str) -> Option<&str> {
    mountinfo.lines().find_map(|line| {
        let mut fields = line.split(' ');
        let number = fields.next()?;
        (fields.nth(3)? == "/").then_some(number)
    })
}

/// For whoever has started a detached daemon: a line for the user if it is killed when a system service ends.
pub fn ends_with_the_service() -> Option<String> {
    let groups = fs::read_to_string("/proc/self/cgroup").ok()?;
    let service = system_service(&groups)?;
    let end = Instant::now() + SYSTEMD_LIMIT;
    let mut systemctl = Command::new("systemctl");
    systemctl.args(["show", "--property=LoadState,KillMode", "--", service]);
    if !kills_all(&ask(&mut systemctl, end)?) {
        return None;
    }
    // SAFETY: getuid has no preconditions and cannot fail.
    let uid = unsafe { libc::getuid() };
    let cure = cure(
        env::var_os(RUNTIME_DIR).as_deref(),
        uid,
        lingers(uid, end),
        has_the_same_files(uid, end),
    );
    Some(format!(
        "qrun: the daemon runs inside {service}, and is killed with its jobs when that service ends; {cure}\n"
    ))
}

/// What keeps the next daemon out of a system service whose `XDG_RUNTIME_DIR` is `named`.
fn cure(named: Option<&OsStr>, uid: u32, lingers: bool, same_files: bool) -> String {
    let folder = Path::new(RUNTIME_DIRS).join(uid.to_string());
    let is_right = named.is_some_and(|n| Path::new(n) == folder);
    let linger = format!("\"sudo loginctl enable-linger {uid}\"");
    let manager = "the systemd user manager of this user, which would keep it out of that,";
    if !same_files && !(is_right && lingers) {
        let set = format!("set {RUNTIME_DIR}={} in the service", folder.display());
        let steps = match (is_right, lingers) {
            (false, true) => set,
            (false, false) => format!("{set} and run {linger}"),
            (true, _) => format!("run {linger}"),
        };
        format!(
            "a daemon outside it may not see the files that only this service has, such as a /tmp of its own; \
             if no job needs those, {steps}"
        )
    } else if named.is_some() && !is_right {
        format!("{manager} cannot be reached with this {RUNTIME_DIR}")
    } else if !lingers {
        format!("after {linger} the next daemon is kept out of that")
    } else {
        format!("{manager} does not answer")
    }
}

/// The system service that a process belongs to, by its `/proc/PID/cgroup`. The services of a user manager are in
/// `user.slice`, as are logins.
fn system_service(groups: &str) -> Option<&str> {
    // The first is of cgroup v2, the other of v1.
    let path = groups.lines().find_map(|l| {
        l.strip_prefix("0::/")
            .filter(|path| !path.is_empty())
            .or_else(|| l.split_once(":name=systemd:/").map(|(_, path)| path))
    })?;
    let mut parts = path.split('/').take_while(|part| *part != "user.slice");
    parts.find(|part| part.ends_with(".service"))
}

/// Whether systemd ends all processes of a service with it, by what `systemctl show` says. `cron.service`, for one, has
/// `KillMode=process`. Of a service that it does not know, as in a container, it gives the default.
fn kills_all(show: &str) -> bool {
    let has = |line: &str| show.lines().any(|l| l == line);
    has("LoadState=loaded") && (has("KillMode=control-group") || has("KillMode=mixed"))
}

/// Arguments of `systemd-run`. systemd picks the name of the unit, so that one that is just ending is
/// never in the way: the daemon's own lock keeps it single.
/// - No `--quiet`: with it a failed start has no reason.
/// - `WorkingDirectory`: `--working-directory=/` does nothing (tried with systemd 255).
/// - `KillMode`: systemd would end everything the jobs started when the daemon ends, also what has left
///   its job on purpose.
/// - `OOMPolicy`: systemd would stop the daemon when the kernel ends a job that uses too much memory.
fn systemd_args(daemon: &Daemon) -> Vec<OsString> {
    let with = |start: &str, value: &OsStr| {
        let mut arg = OsString::from(start);
        arg.push(value);
        arg
    };
    let mut args: Vec<OsString> = ["--user", "--collect", "--property=WorkingDirectory=/"]
        .map(OsString::from)
        .into();
    args.push(with(
        "--description=qrun daemon in ",
        daemon.dir.as_os_str(),
    ));
    for (key, value) in &daemon.env {
        args.push(with(&format!("--setenv={key}="), value));
    }
    for property in ["Type=exec", "KillMode=process", "OOMPolicy=continue"] {
        args.push(format!("--property={property}").into());
    }
    for stream in ["StandardOutput", "StandardError"] {
        let start = format!("--property={stream}=append:");
        args.push(with(&start, daemon.log.as_os_str()));
    }
    args.extend(["--".into(), daemon.exe.clone().into(), "daemon".into()]);
    args
}

/// A detached daemon that starts. Its parent is `qrun detach-daemon`, a child of this process, which sees how the
/// daemon ends. This process cannot be the parent itself: it may go on for hours, and some agent harnesses end a
/// command with all its descendants. That would end the daemon and every job.
///
/// Dropping this ends the parent, and the system's first process inherits the daemon. The caller of `launch` holds
/// the lock until after that, so there is no job yet that a harness could end with the daemon.
pub struct Starting(Child);

/// What `detach-daemon` prints before the daemon's process id.
const STARTED: &str = "started ";

impl Starting {
    /// Why there is no daemon, if it has ended or could not be started.
    pub fn ended(&mut self) -> Option<String> {
        let status = self.0.try_wait().ok()??;
        let mut report = String::new();
        let _ = self.0.stdout.take()?.read_to_string(&mut report);
        no_daemon(&report, status)
    }
}

/// `report` is all that `detach-daemon` has printed, and `status` is how it ended itself.
fn no_daemon(report: &str, status: ExitStatus) -> Option<String> {
    let at_once = |status| Some(format!("it ended at once ({status})"));
    if report.is_empty() {
        return at_once(status);
    }
    let Some(started) = report.strip_prefix(STARTED) else {
        return Some(report.trim_end().to_string());
    };
    // Without a second line somebody has ended the parent, and the daemon may well live.
    let raw = started.lines().nth(1)?.parse().ok()?;
    at_once(ExitStatus::from_raw(raw))
}

impl Drop for Starting {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
        let mut report = String::new();
        if let Some(mut out) = self.0.stdout.take() {
            let _ = out.read_to_string(&mut report);
        }
        let pid = report.strip_prefix(STARTED).and_then(|r| r.lines().next());
        if let Some(pid) = pid.and_then(|pid| pid.parse().ok()) {
            // As the first process of a container, this one is the parent now, and must not leave a zombie.
            // Otherwise the call fails at once.
            // SAFETY: no pointer but null, which the call allows.
            std::thread::spawn(move || unsafe { libc::waitpid(pid, std::ptr::null_mut(), 0) });
        }
    }
}

/// Run the daemon as a process of its own, detached from everything that belongs to the caller.
///
/// The parent is a program, not only a fork: a fork would keep the caller's open files, and with them its lock.
fn detached(daemon: &Daemon) -> io::Result<Starting> {
    plain(daemon, "detach-daemon")?
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .map(Starting)
}

/// `qrun detach-daemon`: start the daemon and stay until it has ended, or until the command that needs it closes
/// stdin, also by ending.
pub fn detach_daemon(daemon: &Daemon) -> i32 {
    let say = |line: String| {
        // If nobody reads it any more, nobody needs it.
        let _ = writeln!(io::stdout(), "{line}");
    };
    keep_open_files_from_children();
    let child = plain(daemon, "daemon").and_then(|mut cmd| {
        detach(&mut cmd);
        cmd.spawn()
    });
    let mut child = match child {
        Ok(child) => child,
        Err(e) => {
            say(format!("cannot start it: {e}"));
            return 1;
        }
    };
    say(format!("{STARTED}{}", child.id()));
    std::thread::spawn(|| {
        let _ = io::copy(&mut io::stdin(), &mut io::sink());
        std::process::exit(0);
    });
    if let Ok(status) = child.wait() {
        say(status.into_raw().to_string());
    }
    0
}

/// `qrun COMMAND` with nothing of the caller but what `detach` takes away.
fn plain(daemon: &Daemon, command: &str) -> io::Result<Command> {
    let out = OpenOptions::new()
        .create(true)
        .append(true)
        .open(&daemon.log)?;
    let err = out.try_clone()?;
    let mut cmd = Command::new(&daemon.exe);
    cmd.arg(command)
        .current_dir("/")
        .env_clear()
        .envs(daemon.env.iter().map(|(k, v)| (k, v)))
        .stdin(Stdio::null())
        .stdout(out)
        .stderr(err);
    Ok(cmd)
}

/// Give a command a session of its own and the usual umask, signal actions, limits and nice value. A nice
/// value above 0 stays unless the system lets this user lower it, and so does a lowered hard limit.
///
/// The soft limits on open files, stack and core files stay as they are: their usual value is below the hard
/// limit, and nothing says what it is.
fn detach(cmd: &mut Command) {
    // SAFETY: only async-signal-safe system calls, and no memory of the parent is touched. The calls
    // whose result is ignored change nothing when they fail.
    unsafe {
        cmd.pre_exec(|| {
            if libc::setsid() == -1 {
                return Err(io::Error::last_os_error());
            }
            libc::umask(0o022);
            for signal in 1..32 {
                libc::signal(signal, libc::SIG_DFL);
            }
            for resource in [
                libc::RLIMIT_CPU,
                libc::RLIMIT_FSIZE,
                libc::RLIMIT_DATA,
                libc::RLIMIT_AS,
                libc::RLIMIT_RSS,
                libc::RLIMIT_NPROC,
                libc::RLIMIT_MEMLOCK,
            ] {
                let mut limit = libc::rlimit {
                    rlim_cur: 0,
                    rlim_max: 0,
                };
                if libc::getrlimit(resource, &mut limit) == 0 {
                    limit.rlim_cur = limit.rlim_max;
                    libc::setrlimit(resource, &limit);
                }
            }
            libc::setpriority(libc::PRIO_PROCESS, 0, 0);
            Ok(())
        });
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    fn daemon() -> Daemon {
        Daemon {
            exe: "/opt/a & b/<qrun>".into(),
            dir: "/no such dir/q".into(),
            log: "/no such dir/q/daemon.log".into(),
            env: vec![("HOME", "/home/me".into()), ("NO_COLOR", "1".into())],
        }
    }

    #[test]
    fn macos_always_uses_launchd_and_linux_systemd_if_it_answers() {
        let no = || panic!("asked for nothing");
        let not_that = || panic!("asked for nothing");
        assert_eq!(way(true, no, not_that), Way::Launchd);
        for folder in [None, Some("/run/user/7".into())] {
            let answers = || Some(folder.clone());
            assert_eq!(way(false, answers, not_that), Way::Systemd(folder.clone()));
        }
        assert_eq!(way(false, || None, || None), Way::Detached);
    }

    #[test]
    fn no_daemon_is_started_where_the_sandbox_would_kill_it() {
        let killed = || Some("why".to_string());
        assert_eq!(way(false, || None, killed), Way::Nowhere("why".into()));
    }

    #[test]
    fn the_folder_of_the_user_manager_is_found_only_if_nobody_names_one_and_it_is_the_users() {
        let folders = env::temp_dir().join(format!("qrun-folders-{}", std::process::id()));
        // SAFETY: getuid has no preconditions and cannot fail.
        let uid = unsafe { libc::getuid() };
        let own = folders.join(uid.to_string());
        fs::create_dir_all(&own).unwrap();
        // The folders of others: one that belongs to somebody else, a link, and none.
        let (other, link) = (uid + 1, uid + 2);
        fs::create_dir(folders.join(other.to_string())).unwrap();
        std::os::unix::fs::symlink(&own, folders.join(link.to_string())).unwrap();
        let find = |named: Option<&str>, uid| unnamed_folder(named.map(Into::into), &folders, uid);
        let found = find(None, uid);
        let named = [find(Some("/no/such"), uid), find(Some(""), uid)];
        let others = [other, link, uid + 3].map(|uid| find(None, uid));
        fs::remove_dir_all(&folders).unwrap();
        assert_eq!(found, Some(own));
        assert_eq!(named, [None, None]);
        assert_eq!(others, [None, None, None]);
    }

    #[test]
    fn a_program_that_hangs_is_asked_no_longer_than_until_the_end() {
        let sh = |script: &str, limit| {
            let end = Instant::now() + Duration::from_secs(limit);
            ask(Command::new("sh").args(["-c", script]), end)
        };
        assert_eq!(sh("echo hi", 60), Some("hi\n".into()));
        assert_eq!(sh("echo hi; exit 1", 60), None);
        let start = Instant::now();
        assert_eq!(sh("exec sleep 60", 0), None);
        assert!(start.elapsed() < Duration::from_secs(30));
        assert_eq!(ask(&mut Command::new("/no/program"), start), None);
    }

    #[test]
    fn a_system_service_is_known_by_the_control_group() {
        for (groups, service) in [
            ("0::/system.slice/agent.service\n", Some("agent.service")),
            (
                "0::/my.slice/my-ci.slice/r@1.service/sub\n",
                Some("r@1.service"),
            ),
            (
                "4:memory:/x.service\n1:name=systemd:/system.slice/a.service\n0::/\n",
                Some("a.service"),
            ),
            ("0::/user.slice/user-7.slice/session-3.scope\n", None),
            (
                "0::/user.slice/user-7.slice/user@7.service/app.slice/a.service\n",
                None,
            ),
            ("0::/system.slice/docker-1a.scope\n", None),
            ("0::/init.scope\n", None),
            ("0::/\n", None),
            ("", None),
        ] {
            assert_eq!(system_service(groups), service, "{groups}");
        }
    }

    #[test]
    fn the_cure_for_a_daemon_in_a_service_is_one_that_works() {
        let right = Some("/run/user/7");
        let of = |named: Option<&str>, lingers, same| cure(named.map(OsStr::new), 7, lingers, same);
        let linger = "after \"sudo loginctl enable-linger 7\" the next daemon is kept out of that";
        assert_eq!(of(None, false, true), linger);
        assert_eq!(of(right, false, true), linger);
        for named in [None, right] {
            assert!(of(named, true, true).ends_with(" does not answer"));
        }
        for named in ["/no/such", ""] {
            for lingers in [true, false] {
                let line = of(Some(named), lingers, true);
                let end = " cannot be reached with this XDG_RUNTIME_DIR";
                assert!(line.ends_with(end), "{line}");
            }
        }
        // With files of its own, lingering alone would change nothing.
        let set = "if no job needs those, set XDG_RUNTIME_DIR=/run/user/7 in the service";
        let both = format!("{set} and run \"sudo loginctl enable-linger 7\"");
        for named in [None, Some("/no/such")] {
            assert!(of(named, true, false).ends_with(set));
            assert!(of(named, false, false).ends_with(&both));
        }
        assert!(of(right, false, false)
            .ends_with("if no job needs those, run \"sudo loginctl enable-linger 7\""));
        assert!(of(right, true, false).ends_with(" does not answer"));
    }

    #[test]
    fn a_mount_namespace_is_known_by_the_mount_at_its_root() {
        let mounts = "154 153 0:5 / /dev rw - devtmpfs none rw\n\
                      153 90 254:17 / / rw,relatime shared:1 - ext4 /dev/vda rw\n";
        assert_eq!(root_mount(mounts), Some("153"));
        assert_eq!(
            root_mount("154 153 0:5 / /dev rw - devtmpfs none rw\n"),
            None
        );
        assert_eq!(root_mount(""), None);
        assert_eq!(main_pid("MainPID=812\n"), Some(812));
        assert_eq!(main_pid("MainPID=0\n"), Some(0));
        assert_eq!(main_pid(""), None);
    }

    #[test]
    fn not_every_service_kills_what_it_leaves() {
        for mode in ["control-group", "mixed"] {
            assert!(kills_all(&format!("KillMode={mode}\nLoadState=loaded\n")));
            assert!(!kills_all(&format!(
                "KillMode={mode}\nLoadState=not-found\n"
            )));
        }
        for mode in ["process", "none"] {
            assert!(!kills_all(&format!("KillMode={mode}\nLoadState=loaded\n")));
        }
        assert!(!kills_all(""));
    }

    #[test]
    fn the_user_domain_is_used_without_a_graphical_login() {
        assert_eq!(domains(501, true), ["gui/501", "user/501"]);
        assert_eq!(domains(501, false), ["user/501", "gui/501"]);
    }

    #[test]
    fn each_directory_has_its_own_label_that_never_changes() {
        assert_eq!(
            label(Path::new("/no/a")),
            "dev.qrun.daemon.672002c9c8d07c25"
        );
        assert_ne!(label(Path::new("/no/a")), label(Path::new("/no/b")));
        assert_eq!(
            label(Path::new("/usr/bin/../lib")),
            label(Path::new("/usr/lib"))
        );
    }

    /// Whatever the path of the daemon's directory is, also an empty one.
    #[test]
    fn what_is_unloaded_always_names_a_job() {
        for dir in ["", "/", ".", "/no such/daemon", "/a/b/"] {
            for gui_exists in [true, false] {
                for target in targets(501, gui_exists, &label(Path::new(dir))) {
                    assert!(is_job(&target), "{dir:?}: {target}");
                    assert!(is_job(&format!("{target}{TRIAL}")), "{dir:?}: {target}");
                }
            }
        }
        // Were there no label, the check would refuse what is left.
        for target in targets(501, true, "") {
            assert!(!is_job(&target), "{target}");
        }
    }

    /// This asks only the check. A call of `unload` would end the session of whoever runs the tests, once the check
    /// is lost.
    #[test]
    fn only_a_job_of_qrun_is_unloaded() {
        let label = label(Path::new("/no/a"));
        for domain in domains(501, true) {
            assert!(is_job(&format!("{domain}/{label}")));
            assert!(is_job(&format!("{domain}/{label}{TRIAL}")));
            let none = [LABEL, "dev.qrun.daemon..trial", "dev.qrun.daemon.1 x"];
            for other in ["", "/", "com.example.other"].into_iter().chain(none) {
                let target = format!("{domain}/{other}");
                assert!(!is_job(&target), "{target}");
            }
            assert!(!is_job(&domain));
        }
        let [no_user, system] = ["gui/", "system"].map(|domain| format!("{domain}/{label}"));
        for target in ["", &label, &no_user, &system] {
            assert!(!is_job(target), "{target}");
        }
    }

    #[test]
    fn finds_the_process_of_a_job() {
        let print = "gui/501/x = {\n\tstate = running\n\truns = 1\n\tpid = 123\n}\n";
        assert_eq!(pid(print), Some(123));
        assert_eq!(pid("gui/501/x = {\n\tstate = not running\n}\n"), None);
    }

    #[test]
    #[cfg(target_os = "macos")]
    fn a_job_that_launchd_does_not_know_counts_as_unloaded() {
        // SAFETY: getuid has no preconditions and cannot fail.
        let [domain, _] = domains(unsafe { libc::getuid() }, false);
        let target = format!("{domain}/{}", label(Path::new("/no such dir/q")));
        assert_eq!(unload(&target), Ok(()));
        assert!(unload("no-domain/x")
            .unwrap_err()
            .ends_with(" is not a job of qrun"));
    }

    #[test]
    fn the_definition_escapes_paths_and_asks_for_full_priority() {
        let d = definition(&daemon(), "the-label", true).unwrap();
        for part in [
            "<key>Label</key><string>the-label</string>",
            "<array><string>/opt/a &amp; b/&lt;qrun&gt;</string><string>daemon</string></array>",
            "<key>HOME</key><string>/home/me</string>",
            "<key>ProcessType</key><string>Interactive</string>",
            "<key>RunAtLoad</key><true/>",
        ] {
            assert!(d.contains(part), "{part} is not in {d}");
        }
        let mut odd = daemon();
        odd.exe = OsStr::from_bytes(b"/\xff").into();
        assert!(definition(&odd, "x", true).unwrap_err().contains("UTF-8"));
    }

    #[test]
    fn systemd_gets_a_transient_user_unit() {
        let args: Vec<String> = systemd_args(&daemon())
            .into_iter()
            .map(|a| a.into_string().unwrap())
            .collect();
        assert_eq!(
            args,
            [
                "--user",
                "--collect",
                "--property=WorkingDirectory=/",
                "--description=qrun daemon in /no such dir/q",
                "--setenv=HOME=/home/me",
                "--setenv=NO_COLOR=1",
                "--property=Type=exec",
                "--property=KillMode=process",
                "--property=OOMPolicy=continue",
                "--property=StandardOutput=append:/no such dir/q/daemon.log",
                "--property=StandardError=append:/no such dir/q/daemon.log",
                "--",
                "/opt/a & b/<qrun>",
                "daemon",
            ]
        );
    }

    #[test]
    fn the_end_of_a_detached_daemon_is_told_from_the_end_of_its_parent() {
        let (killed, one) = (ExitStatus::from_raw(9), ExitStatus::from_raw(1 << 8));
        let ended = |report| no_daemon(report, one);
        for (report, reason) in [
            ("started 12\n32000\n", "it ended at once (exit status: 125)"),
            ("started 12\n6\n", "it ended at once (signal: 6 (SIGABRT))"),
            ("cannot start it: no\n", "cannot start it: no"),
            // It did not get as far as the daemon.
            ("", "it ended at once (exit status: 1)"),
        ] {
            assert_eq!(ended(report).as_deref(), Some(reason));
        }
        assert_eq!(no_daemon("started 12\n", killed), None);
    }

    #[test]
    fn a_detached_process_has_the_usual_umask_and_signals() {
        let mut cmd = Command::new("sh");
        cmd.args(["-c", "umask; kill -QUIT $$; echo survived"]);
        // SAFETY: both calls are async-signal-safe.
        unsafe {
            cmd.pre_exec(|| {
                libc::umask(0o077);
                libc::signal(libc::SIGQUIT, libc::SIG_IGN);
                Ok(())
            });
        }
        detach(&mut cmd);
        let o = cmd.output().unwrap();
        assert_eq!(String::from_utf8_lossy(&o.stdout), "0022\n");
        assert_eq!(o.status.signal(), Some(libc::SIGQUIT));
    }
}
