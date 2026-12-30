//! Runs the built binary. Every test has a `QRUN_HOME` of its own, and with it a daemon of its own,
//! which is stopped at the end, also when the test fails.
use pueue_lib::message::{
    AddRequest, EnqueueRequest, GroupRequest, ParallelRequest, PauseRequest, StartRequest,
    TaskSelection,
};
use pueue_lib::network_blocking::protocol::{receive_bytes, send_bytes, GenericBlockingStream};
use pueue_lib::{BlockingClient, Request, Response};
use qrun::tree::{self, Process, State};
use serde_json::Value;
use std::collections::BTreeSet;
use std::ffi::OsStr;
use std::fs::{File, OpenOptions, TryLockError};
use std::io::{Read, Seek, SeekFrom, Write};
use std::os::fd::{AsRawFd, FromRawFd};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt};
use std::os::unix::net::{UnixListener, UnixStream};
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

struct Env {
    group: &'static str,
    home: PathBuf,
}

/// Wait until `done` says so. False if that takes longer than 10 seconds.
fn within_10s(mut done: impl FnMut() -> bool) -> bool {
    let deadline = Instant::now() + Duration::from_secs(10);
    while !done() {
        if Instant::now() > deadline {
            return false;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    true
}

/// The command line of a process, or `None` if there is no such process. A zombie has ended.
fn process(pid: &str) -> Option<String> {
    let o = Command::new("ps")
        .args(["-o", "stat=,command=", "-p", pid])
        .output()
        .unwrap();
    let line = out(&o).trim().to_string();
    (!line.is_empty() && !line.starts_with('Z')).then_some(line)
}

/// The processes that `is_own` picks by the numbers of the group, the process and its parent, and by the line itself,
/// for the message of a test that fails. After the numbers come state, age and command.
fn listed(is_own: impl Fn(&[&str], &str) -> bool) -> String {
    let o = Command::new("ps")
        .args(["-A", "-o", "pgid=,pid=,ppid=,stat=,etime=,command="])
        .output()
        .unwrap();
    let all = out(&o);
    let own = all.lines().filter(|l| {
        let numbers: Vec<&str> = l.split_whitespace().take(3).collect();
        is_own(&numbers, l)
    });
    own.collect::<Vec<_>>().join("\n")
}

fn signal(pid: &str, name: &str) {
    let s = Command::new("kill").args([name, pid]).status().unwrap();
    assert!(s.success(), "kill {name} {pid}");
}

/// Lets a command have no open files but its own stdin, stdout and stderr. On macOS Rust makes a pipe
/// first and marks it close-on-exec after that. A child that another test starts in between gets the
/// pipe too, and `output` then returns only when that child has ended. So whatever a test starts that
/// may live for seconds goes through here.
fn own_files_only(c: &mut Command) -> &mut Command {
    // They are not closed, because one of them is how `Command` learns that the start failed.
    // SAFETY: only async-signal-safe system calls. For a number that is not open the call does nothing.
    unsafe {
        c.pre_exec(|| {
            for fd in 3..1024 {
                libc::fcntl(fd, libc::F_SETFD, libc::FD_CLOEXEC);
            }
            Ok(())
        })
    }
}

/// How long a command may take. Every job here ends long before that, also on a machine under load.
const COMMAND_LIMIT: Duration = Duration::from_secs(120);

/// What a command of qrun has printed, once it has ended. Fails if that takes too long: a `run` or a `wait` goes on for
/// as long as its job does not end. `what` says which one it is. The message shows what it has printed, and which of the
/// tests' jobs run.
fn ended_in_time(c: Child, what: &str) -> Output {
    let pid = c.id().to_string();
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || tx.send(c.wait_with_output().unwrap()));
    rx.recv_timeout(COMMAND_LIMIT).unwrap_or_else(|_| {
        let homes = format!("-{}-", std::process::id());
        let run = listed(|n, l| n[1..].contains(&&*pid) || l.contains("/q-") && l.contains(&homes));
        // Otherwise it would start the daemon again once that is stopped.
        let _ = Command::new("kill").args(["-KILL", &pid]).status();
        let printed = match rx.recv_timeout(Duration::from_secs(10)) {
            Ok(o) => format!("{:?} and {:?}", out(&o), err(&o)),
            Err(_) => "unknown, something else holds its output open".into(),
        };
        panic!(
            "still running after {COMMAND_LIMIT:?}: process {pid}, {what}\nprinted: {printed}\nthese run:\n{run}"
        )
    })
}

/// The arguments of a command, and its `QRUN_HOME`.
fn named(c: &Command) -> String {
    let args: Vec<_> = c.get_args().map(OsStr::to_string_lossy).collect();
    let mut envs = c.get_envs();
    let home = envs.find_map(|(k, v)| v.filter(|_| k == "QRUN_HOME"));
    let home = home.unwrap_or_default().to_string_lossy();
    format!("{} in {home}", args.join(" "))
}

trait InTime {
    /// `output` for a command that queues a job or waits for one.
    fn output_in_time(&mut self) -> Output;
}

impl InTime for Command {
    fn output_in_time(&mut self) -> Output {
        self.stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        ended_in_time(self.spawn().unwrap(), &named(self))
    }
}

/// A command that runs beside the test. When the test fails it has ended before `Env` stops the
/// daemon (locals are dropped in reverse order); otherwise it would start the daemon again. It gets
/// time to end by itself, because one that is killed may leave a daemon that is still starting.
struct Background(Option<Child>, String);

impl Background {
    fn start(mut c: Command) -> Background {
        own_files_only(&mut c);
        c.stdout(Stdio::piped()).stderr(Stdio::piped());
        Background(Some(c.spawn().unwrap()), named(&c))
    }

    fn output(mut self) -> Output {
        ended_in_time(self.0.take().unwrap(), &self.1)
    }

    /// Fails if the command does not end by itself. Its input stays open until then.
    fn output_within_10s(mut self) -> Output {
        let c = self.0.as_mut().unwrap();
        let ended = within_10s(|| matches!(c.try_wait(), Ok(Some(_))));
        assert!(ended, "still running after 10s: {}", self.1);
        self.output()
    }
}

impl Drop for Background {
    fn drop(&mut self) {
        if let Some(c) = &mut self.0 {
            if !within_10s(|| matches!(c.try_wait(), Ok(Some(_)))) {
                let _ = c.kill();
                let _ = c.wait();
            }
        }
    }
}

impl Env {
    /// Keep `name` short: the path of the daemon's socket may have about 100 characters, and a
    /// temporary directory on macOS takes 50 of them.
    ///
    /// The number keeps tests with the same name apart, which run at the same time in one process.
    fn new(name: &str) -> Env {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let number = NEXT.fetch_add(1, Ordering::Relaxed);
        let home = format!("q-{name}-{}-{number}", std::process::id());
        let home = std::env::temp_dir().join(home);
        std::fs::create_dir(&home).unwrap();
        std::fs::write(home.join("config.toml"), "[groups]\ntest = 1\n").unwrap();
        Env {
            group: "test",
            home,
        }
    }

    fn command(&self) -> Command {
        let mut c = Command::new(env!("CARGO_BIN_EXE_qrun"));
        own_files_only(&mut c);
        c.env("QRUN_HOME", &self.home)
            .env("QRUN_CONFIG", self.home.join("config.toml"))
            .env("NO_COLOR", "1")
            // The tests may run under Gemini CLI themselves.
            .env("GEMINI_CLI", "0")
            // Nor does it count what waits in the input of the tests.
            .stdin(Stdio::null());
        c
    }

    fn qrun(&self, args: &[&str]) -> Output {
        self.command().args(args).output_in_time()
    }

    /// `qrun run -g GROUP [extra] -- cmd`
    fn run(&self, extra: &[&str], cmd: &[&str]) -> Output {
        let mut a = vec!["run", "-g", self.group];
        a.extend_from_slice(extra);
        a.push("--");
        a.extend_from_slice(cmd);
        self.qrun(&a)
    }

    /// `qrun submit -g GROUP -- sh -c SCRIPT`, returning the task id.
    fn submit(&self, group: &str, script: &str) -> String {
        let o = self.qrun(&["submit", "-g", group, "--", "sh", "-c", script]);
        assert_eq!(o.status.code(), Some(0), "{}", err(&o));
        out(&o).trim().to_string()
    }

    fn daemon_file(&self, name: &str) -> PathBuf {
        self.home.join("daemon").join(name)
    }

    /// The process id of this test's daemon, if it runs. The files of a daemon that was killed can hold
    /// the id of somebody else's process, but nobody holds its `daemon.lock` any more. `ps` cannot tell
    /// alone: it may print a process without its arguments, as `(qrun)`.
    fn daemon_pid(&self) -> Option<String> {
        let pid = std::fs::read_to_string(self.daemon_file("pueue.pid")).ok()?;
        let lock = self.daemon_file("daemon.lock");
        let held = File::open(&lock).ok()?.try_lock();
        let held = matches!(held, Err(TryLockError::WouldBlock));
        let holder = std::fs::read_to_string(&lock).ok()?;
        // A command that looks for a daemon, or a new daemon that has not written its id yet, holds
        // the lock while the files are still those of the old one.
        (held && holder == pid && process(&pid)?.contains("qrun")).then_some(pid)
    }

    /// Stop the daemon with SIGTERM and wait for its end.
    fn stop_daemon(&self) {
        let pid = self.daemon_pid().expect("a running daemon");
        signal(&pid, "-TERM");
        assert!(within_10s(|| process(&pid).is_none()), "still running");
    }

    fn state(&self) -> Value {
        let text = std::fs::read_to_string(self.daemon_file("state.json")).unwrap();
        serde_json::from_str(&text).unwrap()
    }
}

/// The id that qrun gave to a task in the daemon's state.
fn number(task: &Value) -> &str {
    let label = task["label"].as_str().unwrap_or_default();
    label.split(' ').next().unwrap()
}

/// What only the tests of `cancel` need.
impl Env {
    /// `qrun run -g test -- sh -c SCRIPT` beside the test. Returns once its task is queued, with the
    /// id of the task. The daemon has to run, and SCRIPT must not hold a single quote.
    fn run_beside(&self, script: &str) -> (Background, String) {
        let mut c = self.command();
        c.args(["run", "-g", "test", "--", "sh", "-c", script]);
        let run = Background::start(c);
        let mut id = None;
        let queued = within_10s(|| {
            let state = self.state();
            let mut tasks = state["tasks"].as_object().unwrap().iter();
            id = tasks
                .find(|(_, t)| t["original_command"].as_str().unwrap().contains(script))
                .map(|(_, t)| number(t).to_string());
            id.is_some()
        });
        assert!(queued, "no task for {script}");
        (run, id.unwrap())
    }

    fn wait_beside(&self, id: &str) -> Background {
        let mut c = self.command();
        c.args(["wait", id]);
        Background::start(c)
    }

    /// The word for the state of a task that the daemon holds.
    fn task_state(&self, id: &str) -> Option<String> {
        let state = self.state();
        let mut tasks = state["tasks"].as_object()?.values();
        let task = tasks.find(|t| number(t) == id)?;
        task["status"].as_object()?.keys().next().cloned()
    }

    /// The saved results of an id, oldest first.
    fn results(&self, id: &str) -> Vec<Value> {
        let Ok(dir) = std::fs::read_dir(self.home.join("logs")) else {
            return vec![];
        };
        let mut paths: Vec<_> = dir.map(|f| f.unwrap().path()).collect();
        paths.retain(|p| p.to_str().unwrap().ends_with(&format!("-{id}.json")));
        paths.sort();
        let read = |p| serde_json::from_slice(&std::fs::read(p).unwrap()).unwrap();
        paths.iter().map(read).collect()
    }

    /// A connection to the daemon, for one request.
    fn connect(&self) -> BlockingClient {
        let secret = std::fs::read(self.daemon_file("shared_secret")).unwrap();
        let stream = UnixStream::connect(self.daemon_file("socket")).unwrap();
        let mut stream: GenericBlockingStream = Box::new(stream);
        send_bytes(&secret, &mut stream).unwrap();
        let version = receive_bytes(&mut stream).unwrap();
        BlockingClient {
            stream,
            daemon_version: String::from_utf8(version).unwrap(),
        }
    }

    /// Ask the daemon for something that qrun never asks for.
    fn ask_daemon(&self, request: Request) -> Response {
        let mut client = self.connect();
        client.send_request(request).unwrap();
        let answer = client.receive_response().unwrap();
        assert!(!matches!(answer, Response::Failure(_)), "{answer:?}");
        answer
    }

    /// From now on, do `hook` when the first request of this kind is on its way to the daemon, before
    /// the daemon gets it. True in the returned value says that it was done.
    fn before_request(
        &self,
        kind: &'static str,
        hook: impl FnOnce() + Send + 'static,
    ) -> Arc<Mutex<bool>> {
        self.before_last_request(&[kind], hook)
    }

    /// `before_request` for the last of several kinds that have to come in this order. Others may come in
    /// between.
    fn before_last_request(
        &self,
        kinds: &[&'static str],
        hook: impl FnOnce() + Send + 'static,
    ) -> Arc<Mutex<bool>> {
        let (socket, real) = (self.daemon_file("socket"), self.daemon_file("real"));
        std::fs::rename(&socket, &real).unwrap();
        let listener = UnixListener::bind(&socket).unwrap();
        let called = Arc::new(Mutex::new(false));
        let hook = Arc::new(Mutex::new((kinds.to_vec(), Some(hook))));
        let result = called.clone();
        // Secret, version, request, answer. Fails when one side is gone, which is no matter.
        let relay = move |client: UnixStream| -> Result<(), pueue_lib::Error> {
            let mut client: GenericBlockingStream = Box::new(client);
            let secret = receive_bytes(&mut client)?;
            let mut daemon: GenericBlockingStream = Box::new(UnixStream::connect(&real)?);
            send_bytes(&secret, &mut daemon)?;
            send_bytes(&receive_bytes(&mut daemon)?, &mut client)?;
            let request = receive_bytes(&mut client)?;
            let has = |part: &[u8]| request.windows(part.len()).any(|w| w == part);
            let next = || {
                let (kinds, hook) = &mut *hook.lock().unwrap();
                // A removal of no task (an empty list in CBOR) only has the queue saved.
                if has(b"Remove\x80") || !has(kinds.first()?.as_bytes()) {
                    return None;
                }
                kinds.remove(0);
                hook.take_if(|_| kinds.is_empty())
            };
            // Not under the lock: it may ask the daemon something itself.
            if let Some(hook) = next() {
                hook();
                *called.lock().unwrap() = true;
            }
            send_bytes(&request, &mut daemon)?;
            send_bytes(&receive_bytes(&mut daemon)?, &mut client)
        };
        std::thread::spawn(move || {
            for client in listener.incoming() {
                let relay = relay.clone();
                std::thread::spawn(move || relay(client.unwrap()));
            }
        });
        result
    }

    /// Stand in for a daemon that greets with this version. Returns how many clients it has greeted,
    /// and how many bytes they sent after that.
    fn greet_with(&self, version: &'static str) -> Arc<Mutex<(usize, usize)>> {
        let socket = self.daemon_file("socket");
        std::fs::rename(&socket, self.daemon_file("real")).unwrap();
        let listener = UnixListener::bind(&socket).unwrap();
        let counts = Arc::new(Mutex::new((0, 0)));
        let result = counts.clone();
        std::thread::spawn(move || {
            for client in listener.incoming() {
                let mut raw = client.unwrap();
                let mut stream: GenericBlockingStream = Box::new(raw.try_clone().unwrap());
                // Fails for a client that only looks whether somebody listens.
                if !receive_bytes(&mut stream).is_ok_and(|secret| !secret.is_empty())
                    || send_bytes(version.as_bytes(), &mut stream).is_err()
                {
                    continue;
                }
                counts.lock().unwrap().0 += 1;
                let mut more = vec![];
                let _ = raw.read_to_end(&mut more);
                counts.lock().unwrap().1 += more.len();
            }
        });
        result
    }

    /// Pause the group of this test, with its running jobs.
    fn pause_group(&self) {
        let tasks = TaskSelection::Group("test".into());
        self.ask_daemon(PauseRequest { tasks, wait: false }.into());
    }
}

impl Drop for Env {
    fn drop(&mut self) {
        let mut left = None;
        if let Some(pid) = self.daemon_pid() {
            let _ = Command::new("kill").args(["-TERM", &pid]).status();
            if !within_10s(|| process(&pid).is_none()) {
                let _ = Command::new("kill").args(["-KILL", &pid]).status();
                left = Some(pid);
            }
        }
        // launchd keeps a job after its process has ended.
        #[cfg(target_os = "macos")]
        let jobs = self.unload_jobs();
        let _ = std::fs::remove_dir_all(&self.home);
        if !std::thread::panicking() {
            assert_eq!(left, None, "the daemon did not stop on SIGTERM");
            #[cfg(target_os = "macos")]
            assert_eq!(jobs, [""; 0], "launchd still holds a job of this test");
        }
    }
}

/// The variables of this process without those that are not UTF-8. `std::env::vars` would print such a
/// value when it panics.
fn own_variables() -> impl Iterator<Item = (String, String)> {
    std::env::vars_os().filter_map(|(k, v)| Some((k.into_string().ok()?, v.into_string().ok()?)))
}

fn err(o: &Output) -> String {
    but_of_a_service(&String::from_utf8_lossy(&o.stderr))
}

/// Without the line of a command that starts a daemon in a system service, as the CI may be one.
fn but_of_a_service(text: &str) -> String {
    let lines = text.split_inclusive('\n');
    lines.filter(|l| !is_of_a_service(l)).collect()
}

fn is_of_a_service(line: &str) -> bool {
    line.starts_with("qrun: the daemon runs inside ")
        && line.contains(".service, and is killed with its jobs when that service ends; ")
}

fn out(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).into_owned()
}

#[test]
fn run_reports_exit_codes() {
    let e = Env::new("exit");
    let ok = e.run(&[], &["echo", "hi"]);
    assert_eq!(ok.status.code(), Some(0), "{}", out(&ok));
    let s = out(&ok);
    assert!(s.contains("hi\n"), "{s}");
    assert!(s.contains("ok (exit 0), waited "), "{s}");
    assert!(s.contains(", ran "), "{s}");

    let bad = e.run(&[], &["sh", "-c", "echo oops; exit 7"]);
    assert_eq!(bad.status.code(), Some(7));
    assert!(out(&bad).contains("failed (exit 7)"), "{}", out(&bad));
}

/// 2 would say that the daemon cannot be reached.
#[test]
fn a_usage_error_exits_125() {
    let e = Env::new("usage");
    for args in [
        &["run", "cargo", "test"][..],
        &["run", "--no-such-option", "--", "true"],
        &["wait", "abc"],
        &["no-such-command"],
        &[],
    ] {
        let o = e.qrun(args);
        assert_eq!(o.status.code(), Some(125), "{args:?}: {}", err(&o));
        assert_eq!(out(&o), "", "{args:?}");
        assert_ne!(err(&o), "", "{args:?}");
    }
    for args in [&["--help"][..], &["--version"], &["run", "--help"]] {
        let o = e.qrun(args);
        assert_eq!(o.status.code(), Some(0), "{args:?}: {}", err(&o));
        assert_eq!(err(&o), "", "{args:?}");
        assert!(out(&o).contains("qrun"), "{args:?}: {}", out(&o));
    }
    assert!(!e.home.join("daemon").exists());
}

#[test]
fn help_says_what_each_argument_is() {
    let e = Env::new("helptext");
    for command in ["run", "submit", "wait", "status", "log", "cancel"] {
        let help = out(&e.qrun(&[command, "--help"]));
        // As `  <ID>  Task id` and `      --json  Print ...`: two spaces stand before the description.
        let named = |l: &&str| l.starts_with("  <") || l.trim_start().starts_with('-');
        let lines: Vec<&str> = help.lines().filter(named).collect();
        assert!(!lines.is_empty(), "{help}");
        for line in lines {
            assert!(line.trim().contains("  "), "{command}: {line:?}");
        }
    }
}

/// The argument that is wrong is repeated, and it can be a whole script.
#[test]
fn a_usage_error_is_short_whatever_the_arguments_are() {
    let e = Env::new("usagelen");
    let run = "Usage: qrun run [OPTIONS] -- <CMD>...";
    let wait = "Usage: qrun wait [OPTIONS] <ID>";
    let all = "Usage: qrun <COMMAND>";
    let start = |s: &str| s.chars().take(59).collect::<String>();
    // The last one is not ASCII, and four bytes long.
    for unit in ["word ", "a\nb\r\n", "\u{1f600}"] {
        let long = unit.repeat(4000);
        let shown = start(&long.replace(['\n', '\r'], " "));
        let option = format!("--{long}");
        for (args, usage) in [
            (&["run", &long][..], run),
            (
                &["submit", &long],
                "Usage: qrun submit [OPTIONS] -- <CMD>...",
            ),
            (&["wait", &long], ""),
            (&["wait", "3", &long], wait),
            (&["run", "--tail", &long, "--", "true"], ""),
            (&[&long], all),
            (&["help", &long], all),
        ] {
            let o = e.qrun(args);
            assert_short_usage_error(&o, usage);
            let quoted = format!("'{shown}…'");
            assert!(err(&o).contains(&quoted), "{}: {}", args[0], err(&o));
        }
        let o = e.qrun(&["run", &option, "--", "true"]);
        assert_short_usage_error(&o, run);
        let json = format!("--json={long}");
        assert_short_usage_error(&e.qrun(&["status", &json]), "Usage: qrun status --json");
    }
    // An ESC ] without an end hides all that follows it. What is not UTF-8 is replaced or refused.
    let o = e.qrun(&["run", "a\u{1b}]0;b\tc\u{9b}d"]);
    assert_short_usage_error(&o, run);
    assert!(err(&o).contains("'a ]0;b c d'"), "{}", err(&o));
    let bytes = b"\xff\n".repeat(4000);
    let bytes = OsStr::from_bytes(&bytes);
    for before in [&["run"][..], &["run", "--"], &["run", "-g"]] {
        let o = e.command().args(before).arg(bytes).output().unwrap();
        assert_short_usage_error(&o, run);
    }
    // The name the program was called by is in the usage line too.
    let o = e.command().arg0("x".repeat(4000)).arg("run").output();
    assert_short_usage_error(&o.unwrap(), "Usage: qrun run");
    assert!(!e.home.join("daemon").exists());
}

fn assert_short_usage_error(o: &Output, usage: &str) {
    let err = err(o);
    assert_eq!(o.status.code(), Some(125), "{err}");
    assert_eq!(out(o), "");
    assert!(err.len() <= 500, "{} bytes: {err}", err.len());
    assert!(err.lines().count() <= 7, "{err}");
    assert!(err.starts_with("error: "), "{err}");
    assert!(err.contains(usage), "{err}");
}

/// After `--` stands a command or an id. The tips that are right stay.
#[test]
fn a_usage_error_does_not_say_to_put_an_option_after_the_dashes() {
    let e = Env::new("usagetip");
    for (args, tip) in [
        (&["submit", "--tail", "5", "--", "true"][..], None),
        (&["run", "--timeout", "5", "--", "true"], None),
        (&["wait", "--timeout", "5", "3"], None),
        (&["run", "-x", "--", "true"], None),
        (
            &["run", "--tial", "5", "--", "true"],
            Some("tip: a similar argument exists: '--tail'"),
        ),
        (&["--tail", "5", "run"], Some("tip: 'run --tail' exists")),
        (&["--", "run"], Some("tip: subcommand 'run' exists")),
    ] {
        let o = e.qrun(args);
        assert_short_usage_error(&o, "Usage: qrun ");
        let tips: Vec<_> = err(&o)
            .lines()
            .filter(|l| l.contains("tip:"))
            .map(String::from)
            .collect();
        assert_eq!(tips.len(), usize::from(tip.is_some()), "{}", err(&o));
        assert!(err(&o).contains(tip.unwrap_or("")), "{}", err(&o));
        assert!(!err(&o).contains("'-- "), "{}", err(&o));
    }
}

#[test]
fn a_long_group_or_directory_is_cut() {
    let e = Env::new("longname");
    let long = "x\n".repeat(1500);
    let shown = |n: usize| "x ".repeat(n).chars().take(n - 1).collect::<String>() + "…";
    let o = e.qrun(&["submit", "-g", &long, "--", "true"]);
    assert_eq!(o.status.code(), Some(0), "{}", err(&o));
    let note = format!("qrun: queued task 0 in group {}\n", shown(60));
    assert_eq!(err(&o), note);
    let o = e.qrun(&["submit", "-C", &long, "--", "true"]);
    assert_one_error_line(&o, 125);
    let line = format!("qrun: bad directory {}: ", shown(1024));
    assert!(err(&o).starts_with(&line), "{}", err(&o));
}

/// The daemon gets the directory as text. With another character in the place of a byte it would be another one.
#[cfg(target_os = "linux")]
#[test]
fn a_directory_that_is_not_utf_8_is_refused_before_anything_is_queued() {
    let e = Env::new("notutf8");
    let dir = e.home.join(OsStr::from_bytes(b"a\xffb"));
    std::fs::create_dir(&dir).unwrap();
    let link = e.home.join("link");
    std::os::unix::fs::symlink(&dir, &link).unwrap();
    let line = format!(
        "qrun: bad directory {}: no job can start there, because the path is not UTF-8; rename that folder\n",
        dir.canonicalize().unwrap().display()
    );
    for command in ["run", "submit"] {
        for given in [&dir, &link] {
            let mut c = e.command();
            c.args([command, "-C"]).arg(given).args(["--", "true"]);
            let o = c.output_in_time();
            assert_one_error_line(&o, 125);
            assert_eq!(err(&o), line);
        }
    }
    let o = e
        .command()
        .args(["run", "--", "true"])
        .current_dir(&dir)
        .output_in_time();
    assert_eq!((err(&o), o.status.code()), (line, Some(125)));
    assert!(!e.home.join("daemon").exists());
}

#[test]
fn a_group_without_a_name_is_never_used() {
    let e = Env::new("noname");
    for command in ["run", "submit"] {
        let o = e.qrun(&[command, "-g", "", "--", "true"]);
        assert_one_error_line(&o, 125);
        assert_eq!(err(&o), "qrun: -g needs the name of a group\n");
    }
    for (variable, group) in [("", "heavy"), ("test", "test")] {
        let mut c = e.command();
        c.env("QRUN_GROUP", variable).args(["run", "--", "true"]);
        let o = c.output_in_time();
        assert_eq!(o.status.code(), Some(0), "{}", err(&o));
        let note = format!(" in group {group}\n");
        assert!(err(&o).contains(&note), "{}", err(&o));
    }
}

#[test]
fn arguments_survive_quoting() {
    let e = Env::new("quote");
    let tricky = "a b 'q' \"d\" $HOME; echo x";
    let o = e.run(&[], &["sh", "-c", "printf '[%s]' \"$0\"", tricky]);
    assert_eq!(o.status.code(), Some(0), "{}", out(&o));
    assert!(out(&o).contains(&format!("[{tricky}]")), "{}", out(&o));
}

/// The shell that runs the line would read one that begins with `-` or `+` as options of its own.
#[test]
fn a_command_that_begins_with_a_dash_is_a_command() {
    let e = Env::new("dash");
    let o = e.run(&[], &["-g", "gpu", "true"]);
    assert_eq!(o.status.code(), Some(127), "{}", out(&o));
    let text = out(&o);
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!((lines.len(), lines[0]), (3, "qrun: 1 line"), "{text}");
    assert!(lines[1].contains("-g: "), "{text}");
    assert!(lines[1].ends_with("not found"), "{text}");

    let path = format!("{}:{}", e.home.display(), std::env::var("PATH").unwrap());
    let names = ["-c", "--", "+x"];
    let program = e.home.join("program");
    std::fs::write(&program, "#!/bin/sh\nprintf '[%s]' \"$@\"\nexit 3\n").unwrap();
    std::fs::set_permissions(&program, PermissionsExt::from_mode(0o755)).unwrap();
    for name in names {
        std::fs::hard_link(&program, e.home.join(name)).unwrap();
    }
    // macOS scans a new program at its first start and holds it until that is done. On a busy machine that took longer
    // than a command may take here. This start waits for the scan, which counts for all links that are there by now.
    let o = Command::new(&program).output().unwrap();
    assert_eq!(o.status.code(), Some(3));
    for name in names {
        let mut c = e.command();
        c.env("PATH", &path);
        c.args(["run", "-g", "test", "--", name, "-a", "b c"]);
        let o = c.output_in_time();
        assert_eq!(o.status.code(), Some(3), "{name}: {}", out(&o));
        assert!(out(&o).contains("\n[-a][b c]\n"), "{name}: {}", out(&o));
    }
}

#[test]
fn tail_limits_output_and_keeps_full_log() {
    let e = Env::new("tail");
    let o = e.run(&["--tail", "3"], &["seq", "1", "100"]);
    let s = out(&o);
    assert!(s.contains("last 3 of 100 lines"), "{s}");
    assert!(s.contains("98\n99\n100\n"), "{s}");
    assert!(!s.contains("\n97\n"), "{s}");
    let log = s.split("log ").last().unwrap().trim();
    let full = std::fs::read_to_string(log).unwrap();
    assert_eq!(full.lines().count(), 100);
}

#[test]
fn without_a_number_of_lines_the_last_60_are_printed() {
    let e = Env::new("sixty");
    let o = e.run(&[], &["seq", "1", "100"]);
    let start = "qrun: last 60 of 100 lines\n41\n42\n";
    assert!(out(&o).starts_with(start), "{}", out(&o));
}

#[test]
fn a_job_runs_in_the_directory_that_was_named() {
    let e = Env::new("dir");
    let run = |dir: &str| {
        let mut c = e.command();
        c.args(["run", "-g", "test", "-C", dir, "--", "pwd", "-P"]);
        out(&c.current_dir("/usr").output_in_time())
    };
    for dir in ["/usr/bin", "bin"] {
        let text = run(dir);
        assert!(text.starts_with("qrun: 1 line\n/usr/bin\n"), "{text}");
    }
}

/// The command goes to a shell as it was given.
#[test]
fn a_job_can_begin_with_a_variable_or_be_a_builtin_of_the_shell() {
    let e = Env::new("shell");
    let o = e.run(&[], &["QRUN_TEST_A=1", "printenv", "QRUN_TEST_A"]);
    assert!(out(&o).starts_with("qrun: 1 line\n1\n"), "{}", out(&o));
    assert_eq!(e.run(&[], &["exit", "4"]).status.code(), Some(4));
}

#[test]
fn a_variable_in_front_of_the_command_can_have_any_value() {
    let e = Env::new("variable");
    let (a, b) = ("QRUN_TEST_A=x y", "QRUN_TEST_B=p*q");
    let o = e.run(&[], &[a, b, "printenv", "QRUN_TEST_A"]);
    assert!(out(&o).starts_with("qrun: 1 line\nx y\n"), "{}", out(&o));

    // Nothing in a value is run or replaced.
    let made = e.home.join("made");
    let touch = format!("touch '{}'", made.display());
    let values = [
        format!("$({touch})"),
        format!("`{touch}`"),
        format!("'; {touch}; '"),
        format!("x\n{touch}\n"),
        "~/x:~/y".to_string(),
        "$HOME \"d\" \\ {a,b} {{ group }} é #".to_string(),
        "a=b c".to_string(),
        String::new(),
    ];
    let names = ["A", "B", "C", "D", "E", "F", "G", "H"].map(|n| format!("QRUN_TEST_{n}"));
    let mut cmd: Vec<String> = names
        .iter()
        .zip(&values)
        .map(|(n, v)| format!("{n}={v}"))
        .collect();
    let shown = names.map(|n| format!("\"${n}\"")).join(" ");
    let script = format!("printf '[%s]' {shown}");
    cmd.extend(["sh".to_string(), "-c".to_string(), script]);
    let cmd: Vec<&str> = cmd.iter().map(String::as_str).collect();
    let o = e.run(&[], &cmd);
    let wanted: String = values.iter().map(|v| format!("[{v}]")).collect();
    assert_eq!(o.status.code(), Some(0), "{}", out(&o));
    assert!(out(&o).contains(&wanted), "{}", out(&o));
    assert!(!made.exists());
}

#[test]
fn an_argument_after_the_command_is_no_variable() {
    let e = Env::new("novariable");
    let o = e.run(&[], &["echo", "QRUN_TEST_A=x y", "B=$HOME"]);
    let text = out(&o);
    assert!(
        text.starts_with("qrun: 1 line\nQRUN_TEST_A=x y B=$HOME\n"),
        "{text}"
    );
}

/// Taken for a variable it would end with exit 0, and nothing would have run.
#[test]
fn a_whole_command_line_in_one_argument_is_no_variable() {
    let e = Env::new("oneargument");
    let o = e.run(&[], &["QRUN_TEST_A=1 true"]);
    assert_eq!(o.status.code(), Some(127), "{}", out(&o));
}

#[test]
fn a_job_has_the_limits_of_the_daemon_and_not_those_of_the_caller() {
    let e = Env::new("umask");
    let script = "echo \"[$(umask) $(ps -o ni= -p $$ | tr -d ' ') $(ulimit -n)]\"";
    let job = ["run", "-g", "test", "--", "sh", "-c", script];
    let line = |o: Output| out(&o).lines().nth(1).unwrap().to_string();
    let usual = line(e.qrun(&job));
    let caller = "umask 077; ulimit -n 300; exec nice -n 5 \"$@\"";
    let o = e.qrun_under(&["sh", "-c", caller, "sh"], &job);
    assert_eq!(line(o), usual);
    let own = line(e.run(&[], &["sh", "-c", &format!("umask 077; {script}")]));
    assert!(own.starts_with("[0077 "), "{own}");
}

/// The shell gets the command as one string, in which each of these characters takes four.
#[test]
fn a_command_that_is_too_long_is_not_started() {
    let e = Env::new("toolong");
    let quotes = "'".repeat(40_000);
    let mut cmd = vec!["true"];
    cmd.extend([quotes.as_str(); 8]);
    let o = e.run(&[], &cmd);
    assert_eq!(o.status.code(), Some(125), "{}", err(&o));
    let text = out(&o);
    let (why, result) = text.split_once('\n').unwrap();
    assert!(why.starts_with("qrun: task 0 cannot start in "), "{why}");
    assert!(why.ends_with(": Argument list too long"), "{why}");
    let start = "qrun: task 0 not started (exit 125), waited ";
    assert!(result.starts_with(start), "{result}");

    // On macOS the environment counts too, so there is no such number.
    if cfg!(target_os = "linux") {
        for (len, code) in [(131_071, 0), (131_072, 125)] {
            let (first, second) = ("x".repeat(60_000), "x".repeat(len - 60_006));
            let o = e.run(&[], &["true", &first, &second]);
            assert_eq!(o.status.code(), Some(code), "{len}: {}", out(&o));
        }
    }
}

/// What only the tests of a terminal need.
impl Env {
    /// Runs qrun with a terminal as its stdout: its exit code, and what it has printed there. That has to
    /// be short, because nobody reads it before the end.
    fn on_terminal(&self, args: &[&str], set: impl FnOnce(&mut Command)) -> (Option<i32>, String) {
        use std::ptr::null_mut;
        let (mut ours, mut its) = (0, 0);
        // SAFETY: two valid places for numbers, and no name, settings or size.
        let opened =
            unsafe { libc::openpty(&mut ours, &mut its, null_mut(), null_mut(), null_mut()) };
        assert_eq!(opened, 0, "{}", std::io::Error::last_os_error());
        // SAFETY: the number is that of a file which is open. No read waits for more than is there.
        unsafe { libc::fcntl(ours, libc::F_SETFL, libc::O_NONBLOCK) };
        // SAFETY: both were just opened, and nobody else has them.
        let (mut ours, its) = unsafe { (File::from_raw_fd(ours), File::from_raw_fd(its)) };
        // As wide as the windows of `--watch` that are compared with it.
        set_size(&ours, 24, 160);
        let mut c = self.command();
        c.args(args).stdout(its.try_clone().unwrap());
        c.stderr(Stdio::null());
        set(&mut c);
        let mut child = c.spawn().unwrap();
        let deadline = Instant::now() + COMMAND_LIMIT;
        let code = loop {
            match child.try_wait().unwrap() {
                Some(status) => break status.code(),
                None if Instant::now() > deadline => {
                    let _ = child.kill();
                    panic!("still running after {COMMAND_LIMIT:?}: {}", named(&c));
                }
                None => std::thread::sleep(Duration::from_millis(20)),
            }
        };
        let mut text = vec![];
        // Ends with an error when nothing is left.
        let _ = ours.read_to_end(&mut text);
        // Open until here, so that nothing is thrown away before it was read.
        drop(its);
        let text = String::from_utf8(text).unwrap();
        (code, text.replace("\r\n", "\n"))
    }
}

#[test]
fn the_result_line_has_a_colour_on_a_terminal() {
    let e = Env::new("colour");
    for (script, code, colour) in [("true", 0, "32"), ("exit 3", 3, "31")] {
        let args = ["run", "-g", "test", "--", "sh", "-c", script];
        let coloured = |c: &mut Command| {
            c.env_remove("NO_COLOR");
        };
        let (status, text) = e.on_terminal(&args, coloured);
        assert_eq!(status, Some(code), "{text:?}");
        let start = format!("qrun: no output\n\u{1b}[{colour}mqrun: task ");
        assert!(text.starts_with(&start), "{text:?}");
        assert!(text.ends_with(".log\u{1b}[0m\n"), "{text:?}");
        let (_, text) = e.on_terminal(&args, |_| ());
        let start = "qrun: no output\nqrun: task ";
        assert!(text.starts_with(start), "{text:?}");
        let o = e.qrun_with(&args, coloured);
        assert!(out(&o).starts_with(start), "{:?}", out(&o));
    }
}

/// The times are those of the daemon.
#[test]
fn a_result_says_how_long_the_job_has_waited_and_run() {
    let e = Env::new("times");
    e.submit("test", &e.until("go"));
    let id = e.submit("test", "sleep 1.2");
    std::thread::sleep(Duration::from_millis(2100));
    e.make("go");
    e.wait_for_state(&id, "Done");
    let state = e.state();
    let mut tasks = state["tasks"].as_object().unwrap().values();
    let done = &tasks.find(|t| number(t) == id).unwrap()["status"]["Done"];
    let [queued, start, end] = ["enqueued_at", "start", "end"].map(|name| {
        let time = done[name].as_str().unwrap();
        time.parse::<chrono::DateTime<chrono::Utc>>().unwrap()
    });
    let seconds = |time: chrono::TimeDelta| time.num_milliseconds() as f64 / 1000.0;
    let (waited, ran) = (seconds(start - queued), seconds(end - start));
    assert!(waited >= 2.0 && ran >= 1.2, "{done}");

    let log = e.future_log(&id);
    let o = e.qrun(&["wait", &id]);
    let [waited_s, ran_s] = [waited, ran].map(qrun::fmt::duration);
    let line = format!(
        "qrun: task {id} ok (exit 0), waited {waited_s}, ran {ran_s}, log {}\n",
        log.display()
    );
    assert!(out(&o).ends_with(&line), "{}, not {line}", out(&o));

    let result = &e.results(&id)[0];
    let created = result["created_at"].as_str().unwrap();
    assert!(created.ends_with("+00:00"), "{created}");
    let expected = serde_json::json!({
        "id": id.parse::<u64>().unwrap(), "group": "test", "command": "sh -c 'sleep 1.2'",
        "dir": std::env::current_dir().unwrap().canonicalize().unwrap(), "created_at": created,
        "result": "ok", "exit": 0, "reason": null, "waited_s": waited, "ran_s": ran, "log": log,
    });
    assert_eq!(*result, expected);
}

/// `dash` stays as the parent of the command, and other shells turn into it.
#[test]
fn a_signal_that_a_shell_has_seen_is_a_failure() {
    let e = Env::new("signal");
    let dash = std::fs::canonicalize("/bin/sh").unwrap().ends_with("dash");
    for (signal, code) in [("SEGV", 139), ("KILL", 137)] {
        let failed = format!(" failed (exit {code}), ");
        let below = format!("sh -c 'kill -{signal} $$'; exit $?");
        let itself = format!("kill -{signal} $$");
        for (script, result) in [
            (below, &*failed),
            (itself, if dash { &failed } else { KILLED }),
        ] {
            let o = e.run(&[], &["sh", "-c", &script]);
            assert!(out(&o).contains(result), "{script}: {}", out(&o));
        }
    }
}

#[test]
fn submit_then_wait_and_dedupe() {
    let e = Env::new("submit");
    let a = e.qrun(&[
        "submit",
        "-g",
        e.group,
        "--",
        "sh",
        "-c",
        "sleep 2; echo done-it; exit 4",
    ]);
    assert_eq!(a.status.code(), Some(0));
    let id1 = out(&a).trim().to_string();
    assert!(id1.parse::<u64>().is_ok(), "{id1}");
    let queued = format!("qrun: queued task {id1} in group test\n");
    assert_eq!((out(&a), err(&a)), (format!("{id1}\n"), queued));
    e.wait_for_state(&id1, "Running");

    let b = e.qrun(&[
        "submit",
        "-g",
        e.group,
        "--",
        "sh",
        "-c",
        "sleep 2; echo done-it; exit 4",
    ]);
    assert_eq!(out(&b), format!("{id1}\n"));
    assert_attached_to_running(&b, &id1);

    let w = e.qrun(&["wait", &id1]);
    assert_eq!(w.status.code(), Some(4), "{}", out(&w));
    assert!(out(&w).contains("done-it"), "{}", out(&w));
    assert!(out(&w).contains("failed (exit 4)"), "{}", out(&w));

    // Finished tasks are cleaned out of pueue, and a second wait still answers from the saved result.
    let st = e.qrun(&["status", "--json"]);
    assert_eq!(out(&st), "[]\n");
    assert_eq!(e.state()["tasks"], serde_json::json!({}));
    let w2 = e.qrun(&["wait", &id1]);
    assert_eq!(w2.status.code(), Some(4), "{}", out(&w2));
}

fn assert_attached_to_running(o: &Output, id: &str) {
    let note = err(o);
    let time = note.strip_prefix("qrun: identical command already running for ");
    let rest = format!("s, attached to task {id}; may miss edits since it began\n");
    let time = time.and_then(|t| t.strip_suffix(&rest));
    assert!(time.is_some_and(|t| t.parse::<f64>().is_ok()), "{note}");
}

/// What only the tests of the notes need.
impl Env {
    /// `qrun submit -g test -- sh -c SCRIPT`: the id, and what it says on stderr.
    fn notes(&self, script: &str) -> (String, String) {
        let o = self.qrun(&["submit", "-g", "test", "--", "sh", "-c", script]);
        assert_eq!(o.status.code(), Some(0), "{}", err(&o));
        (out(&o).trim().into(), err(&o))
    }
}

#[test]
fn the_queued_note_says_how_many_are_ahead() {
    let e = Env::new("ahead");
    // Finished, and in another group: neither is ahead.
    let done = e.submit("test", "true");
    e.wait_for_state(&done, "Done");
    e.submit("other", "sleep 60");
    for (id, ahead) in [("2", ""), ("3", ", 1 ahead"), ("4", ", 2 ahead")] {
        let note = format!("qrun: queued task {id} in group test{ahead}\n");
        assert_eq!(e.notes(&format!("sleep 6{id}")), (id.into(), note));
    }

    let e = Env::new("ahead2");
    e.set_limits("test = 2");
    for (id, ahead) in [("0", ""), ("1", ""), ("2", ", 2 ahead"), ("3", ", 3 ahead")] {
        let note = format!("qrun: queued task {id} in group test{ahead}\n");
        assert_eq!(e.notes(&format!("sleep 6{id}")), (id.into(), note));
    }
}

#[test]
fn the_attached_note_says_whether_the_job_has_started() {
    let e = Env::new("attached");
    let running = e.submit("test", "sleep 60");
    e.wait_for_state(&running, "Running");
    e.submit("test", "sleep 61");
    let queued = e.submit("test", "sleep 62");
    let note =
        format!("qrun: identical command already queued, attached to task {queued}, 2 ahead\n");
    assert_eq!(e.notes("sleep 62"), (queued, note));
    let o = e.qrun(&["submit", "-g", "test", "--", "sh", "-c", "sleep 60"]);
    assert_eq!(out(&o).trim(), running);
    assert_attached_to_running(&o, &running);
}

#[test]
fn only_the_same_command_in_the_same_directory_and_group_is_attached_to() {
    let e = Env::new("differ");
    let submit = |group: &str, dir: &str, seconds: &str, variable: &str| {
        let args = ["submit", "-g", group, "-C", dir, "--", "sleep", seconds];
        let o = e.qrun_with(&args, |c| {
            c.env("QRUN_TEST_VAR", variable);
        });
        (out(&o).trim().to_string(), err(&o).contains("identical"))
    };
    let queued = |id: &str| (id.to_string(), false);
    assert_eq!(submit("test", "/usr", "60", "a"), queued("0"));
    assert_eq!(submit("test", "/usr", "61", "a"), queued("1"));
    assert_eq!(submit("test", "/usr/bin", "60", "a"), queued("2"));
    assert_eq!(submit("other", "/usr", "60", "a"), queued("3"));
    // The environment is not compared.
    assert_eq!(submit("test", "/usr", "60", "b"), ("0".into(), true));
}

/// The first line that a command writes to stderr. It is missing in the output that is read later.
fn first_note(command: &mut Background) -> String {
    let from = command.0.as_mut().unwrap().stderr.as_mut().unwrap();
    let mut line = vec![];
    let mut byte = [0];
    while !line.ends_with(b"\n") && from.read(&mut byte).unwrap() == 1 {
        line.push(byte[0]);
    }
    let line = String::from_utf8(line).unwrap();
    if is_of_a_service(&line) {
        return first_note(command);
    }
    line
}

/// As a harness does at its time limit. The job notes each start in the file `runs`.
fn a_killed_run_leaves_its_job(state: &str) {
    for name in ["-TERM", "-KILL"] {
        let e = Env::new(&format!("left{name}"));
        let blocker = e.submit("test", &e.until("first"));
        e.wait_for_state(&blocker, "Running");
        let runs = e.home.join("runs");
        let job = format!(
            "echo x >> {}; {}; echo hi; exit 3",
            runs.display(),
            e.until("go")
        );
        let (mut run, id) = e.run_beside(&job);
        // Now it waits.
        let note = format!("qrun: queued task {id} in group test, 1 ahead\n");
        assert_eq!(first_note(&mut run), note);
        if state == "Running" {
            e.make("first");
            assert!(within_10s(|| e.lines("runs") == 1), "not started");
        }
        signal(&run.0.as_ref().unwrap().id().to_string(), name);
        let o = run.output_within_10s();
        assert_eq!(o.status.code(), None, "{name}: {}", out(&o));
        e.wait_for_state(&id, state);

        let mut c = e.command();
        c.args(["run", "-g", "test", "--", "sh", "-c", &job]);
        let mut again = Background::start(c);
        let note = first_note(&mut again);
        assert!(note.contains(&format!(", attached to task {id}")), "{note}");
        e.make("first");
        e.make("go");
        let o = again.output_within_10s();
        assert_eq!(o.status.code(), Some(3), "{name}: {}", out(&o));
        assert!(out(&o).starts_with("qrun: 1 line\nhi\n"), "{}", out(&o));
        assert_eq!(e.lines("runs"), 1, "{name}: how often it ran");
        assert_eq!(e.last_id(), id, "{name}: something else was queued");
    }
}

#[test]
fn a_run_that_is_killed_leaves_its_queued_job_in_the_queue() {
    a_killed_run_leaves_its_job("Queued");
}

#[test]
fn a_run_that_is_killed_leaves_its_running_job_alone() {
    a_killed_run_leaves_its_job("Running");
}

/// What stops a command, and what a shell adds to 128.
const STOPS: [(&str, i32); 3] = [
    ("-TERM", libc::SIGTERM),
    ("-INT", libc::SIGINT),
    ("-HUP", libc::SIGHUP),
];

fn goes_on(id: &str) -> String {
    format!(
        "qrun: stopped waiting; task {id} goes on: qrun wait {id} prints its result, qrun cancel {id} ends it\n"
    )
}

impl Background {
    /// Send a signal to the command, which ends by it. Returns what it has printed since then to stdout and stderr.
    fn stop(self, (name, number): (&str, i32)) -> (String, String) {
        signal(&self.0.as_ref().unwrap().id().to_string(), name);
        let o = self.output_within_10s();
        assert_eq!(o.status.signal(), Some(number), "{name}: {}", o.status);
        (out(&o), err(&o))
    }
}

/// What only the tests of a stopped wait need.
impl Env {
    /// A command that is stopped by each signal, also if the tests run under `nohup`.
    fn stoppable(&self, args: &[&str]) -> Command {
        let mut c = self.command();
        c.args(args);
        // SAFETY: the call is async-signal-safe.
        unsafe {
            c.pre_exec(|| {
                for (_, number) in STOPS {
                    libc::signal(number, libc::SIG_DFL);
                }
                Ok(())
            })
        };
        c
    }

    /// `qrun run -g test -- sh -c SCRIPT` beside the test, and its first note.
    fn noted_run(&self, script: &str) -> (Background, String) {
        let c = self.stoppable(&["run", "-g", "test", "--", "sh", "-c", script]);
        let mut run = Background::start(c);
        let note = first_note(&mut run);
        (run, note)
    }

    /// `qrun wait ID` beside the test, once it has seen its task. Nothing else may wait for the task.
    fn wait_that_has_looked(&self, id: &str, set: impl FnOnce(&mut Command)) -> Background {
        // Its requests do not tell: how many come before the look depends on whether these tests run in a job, and on
        // how fast the daemon answers. It locks this file as soon as it can say its line.
        let file = File::open(self.daemon_file("waited").join(id)).unwrap();
        assert!(!is_locked(&file), "somebody waits for {id} already");
        let mut c = self.stoppable(&["wait", id]);
        own_files_only(&mut c);
        c.stdout(Stdio::piped()).stderr(Stdio::piped());
        set(&mut c);
        let wait = Background(Some(c.spawn().unwrap()), format!("wait {id}"));
        assert!(within_10s(|| is_locked(&file)), "it has not looked");
        wait
    }
}

/// Whether another process holds a lock of `fcntl` on the file.
fn is_locked(file: &File) -> bool {
    // SAFETY: a `flock` of zeros is valid and means the whole file, and the number is that of an open file.
    unsafe {
        let mut lock: libc::flock = std::mem::zeroed();
        lock.l_type = libc::F_WRLCK as _;
        lock.l_whence = libc::SEEK_SET as _;
        let asked = libc::fcntl(file.as_raw_fd(), libc::F_GETLK, &raw mut lock);
        assert_ne!(asked, -1, "{}", std::io::Error::last_os_error());
        lock.l_type != libc::F_UNLCK as libc::c_short
    }
}

#[test]
fn a_stopped_run_or_wait_says_that_its_job_goes_on() {
    for stop in STOPS {
        let e = Env::new(&format!("stopped{}", stop.0));
        let said = |id| (String::new(), goes_on(id));
        let blocker = e.submit("test", &e.until("first"));
        e.wait_for_state(&blocker, "Running");
        let job = format!("{}; exit 3", e.until("go"));
        let (run, note) = e.noted_run(&job);
        assert_eq!(note, "qrun: queued task 1 in group test, 1 ahead\n");
        assert_eq!(run.stop(stop), said("1"));

        let (attached, note) = e.noted_run(&job);
        assert!(
            note.contains("already queued, attached to task 1"),
            "{note}"
        );
        assert_eq!(attached.stop(stop), said("1"));

        e.make("first");
        e.wait_for_state("1", "Running");
        let (attached, note) = e.noted_run(&job);
        assert!(
            note.ends_with("attached to task 1; may miss edits since it began\n"),
            "{note}"
        );
        assert_eq!(attached.stop(stop), said("1"));

        assert_eq!(e.wait_that_has_looked("1", |_| ()).stop(stop), said("1"));
        assert_eq!(e.task_state("1").as_deref(), Some("Running"));
        e.make("go");
        assert_eq!(e.qrun(&["wait", "1"]).status.code(), Some(3));
    }
}

/// The daemon does not answer, or somebody holds the lock when the job has ended.
#[test]
fn a_run_that_is_blocked_is_stopped_at_once() {
    let e = Env::new("stopblock");
    let (run, _) = e.noted_run(&e.until("frozen"));
    let pid = e.daemon_pid().expect("a running daemon");
    signal(&pid, "-STOP");
    // It has asked by then. If not, this shows less, and does not fail. The same goes for the pause below.
    std::thread::sleep(Duration::from_millis(500));
    let said = run.stop(STOPS[0]);
    signal(&pid, "-CONT");
    assert_eq!(said, (String::new(), goes_on("0")));
    e.make("frozen");

    let (run, _) = e.noted_run(&format!("{}; exit 3", e.until("locked")));
    let lock = File::open(e.home.join("lock")).unwrap();
    lock.lock().unwrap();
    e.make("locked");
    e.wait_for_state("1", "Done");
    std::thread::sleep(Duration::from_millis(500));
    assert_eq!(run.stop(STOPS[0]), (String::new(), goes_on("1")));
    drop(lock);
    // The line was right: the result is there.
    assert_eq!(e.qrun(&["wait", "1"]).status.code(), Some(3));
}

/// Checks that a command gave up on the daemon with this at the end of its only error line, and printed nothing else.
fn assert_gave_up(o: &Output, end: &str) {
    assert_eq!(out(o), "");
    let text = err(o);
    let line = text.lines().last().unwrap_or_default();
    assert!(line.starts_with("qrun: "), "{text}");
    assert!(line.ends_with(end), "{text}");
    assert_eq!(text.matches("do not run").count(), 1, "{text}");
    assert_eq!(text.matches("qrun wait").count(), 1, "{text}");
}

const MAY_RUN: &str = "; task 0 may still run or have ended, so do not run its command again: qrun wait 0 prints its result";

/// A daemon that is stopped as long as this lives, also in a test that fails: `Env` would have to kill it, and its job
/// would go on for ever.
struct Frozen(String);

impl Frozen {
    fn new(pid: String) -> Frozen {
        signal(&pid, "-STOP");
        Frozen(pid)
    }
}

impl Drop for Frozen {
    fn drop(&mut self) {
        let _ = Command::new("kill").args(["-CONT", &self.0]).status();
    }
}

/// The job goes on, and the daemon does not answer.
#[test]
fn a_run_that_gives_up_on_a_frozen_daemon_says_that_its_job_may_go_on() {
    let e = Env::new("gaveup");
    let (run, note) = e.noted_run(&format!("{}; exit 3", e.until("go")));
    assert_eq!(note, "qrun: queued task 0 in group test\n");
    let pid = e.daemon_pid().expect("a running daemon");
    let frozen = Frozen::new(pid);
    let o = run.output();
    drop(frozen);
    assert_one_error_line(&o, qrun::pueue::Error::QRUN);
    assert!(err(&o).contains("no answer within "), "{}", err(&o));
    assert_gave_up(&o, MAY_RUN);
    // The line was right.
    e.make("go");
    assert_eq!(e.qrun(&["wait", "0"]).status.code(), Some(3));
}

/// A daemon of another version takes its place, so that nobody has to wait for an answer.
#[test]
fn a_wait_that_gives_up_speaks_only_of_a_task_that_it_has_seen() {
    let e = Env::new("gaveup2");
    let id = e.submit("test", &format!("{}; exit 3", e.until("go")));
    let wait = e.wait_that_has_looked(&id, |_| ());
    e.greet_with("99.0.0");
    let o = wait.output();
    assert_one_error_line(&o, qrun::pueue::Error::QRUN);
    assert_gave_up(&o, MAY_RUN);
    for id in ["0", "99"] {
        let o = e.qrun(&["wait", id]);
        assert_one_error_line(&o, qrun::pueue::Error::QRUN);
        assert!(!err(&o).contains("task"), "{}", err(&o));
    }
    e.make("go");
    std::fs::rename(e.daemon_file("real"), e.daemon_file("socket")).unwrap();
    assert_eq!(e.qrun(&["wait", &id]).status.code(), Some(3));
}

/// The daemon goes away when `run` has seen the end of the job and saved its result, and none can be started.
#[test]
fn a_run_that_gives_up_after_the_end_of_its_job_says_that_it_has_ended() {
    let e = Arc::new(Env::new("gaveup3"));
    let (run, _) = e.noted_run(&format!("{}; exit 3", e.until("go")));
    let of_hook = Arc::downgrade(&e);
    let called = e.before_request("Remove", move || {
        // The request is lost with it. What answers from now on is of another version.
        let e = of_hook.upgrade().unwrap();
        e.crash();
        e.greet_with("99.0.0");
    });
    e.make("go");
    let o = run.output();
    assert!(*called.lock().unwrap());
    assert_eq!(
        o.status.code(),
        Some(qrun::pueue::Error::QRUN),
        "{}",
        err(&o)
    );
    assert_gave_up(
        &o,
        "; task 0 has ended, so do not run its command again: qrun wait 0 prints its result",
    );
    assert_eq!(e.qrun(&["wait", "0"]).status.code(), Some(3));
}

#[test]
fn a_line_that_cannot_be_written_keeps_no_stopped_wait() {
    let (_reader, writer) = full_pipe();
    let mut writer = Some(writer);
    for stderr in ["gone", "full"] {
        let e = Env::new(&format!("stop{stderr}"));
        let id = e.submit("test", &e.until("go"));
        let wait = e.wait_that_has_looked(&id, |c| match stderr {
            "gone" => close_stderr(c),
            _ => {
                c.stderr(writer.take().unwrap());
            }
        });
        assert_eq!(wait.stop(STOPS[0]), Default::default(), "{stderr}");
        e.make("go");
    }
}

#[test]
fn a_run_that_has_no_task_yet_is_stopped_without_a_word() {
    let e = Env::new("stopearly");
    assert_eq!(e.qrun(&["status"]).status.code(), Some(0));
    let lock = File::open(e.home.join("lock")).unwrap();
    lock.lock().unwrap();
    for stop in STOPS {
        let run = Background::start(e.stoppable(&["run", "-g", "test", "--", "true"]));
        // It waits for the lock by then. If not, this shows less, and does not fail.
        std::thread::sleep(Duration::from_millis(300));
        assert_eq!(run.stop(stop), Default::default());
    }
}

/// The job has ended then, and a part of its result is printed.
#[test]
fn a_run_that_is_stopped_while_it_prints_does_not_say_that_its_job_goes_on() {
    let e = Env::new("stopprint");
    let script = "i=0; while [ $i -lt 30000 ]; do echo 0123456789; i=$((i+1)); done";
    let args = [
        "run", "-g", "test", "--tail", "30000", "--", "sh", "-c", script,
    ];
    let mut run = Background::start(e.stoppable(&args));
    assert_eq!(first_note(&mut run), "qrun: queued task 0 in group test\n");
    // More is to come than the pipe holds, so it cannot end by itself.
    let from = run.0.as_mut().unwrap().stdout.as_mut().unwrap();
    from.read_exact(&mut [0]).unwrap();
    let (_, said) = run.stop(STOPS[0]);
    assert_eq!(said, "");
}

#[test]
fn a_signal_that_was_ignored_stops_no_run() {
    let e = Env::new("nohup");
    let script = format!("{}; exit 3", e.until("go"));
    let mut c = e.stoppable(&["run", "-g", "test", "--", "sh", "-c", &script]);
    // As `nohup` does. SAFETY: the call is async-signal-safe.
    unsafe {
        c.pre_exec(|| {
            libc::signal(libc::SIGHUP, libc::SIG_IGN);
            Ok(())
        })
    };
    let mut run = Background::start(c);
    assert_eq!(first_note(&mut run), "qrun: queued task 0 in group test\n");
    signal(&run.0.as_ref().unwrap().id().to_string(), "-HUP");
    e.make("go");
    let o = run.output();
    assert_eq!((o.status.code(), err(&o)), (Some(3), String::new()));
}

/// Leads to no user manager, so that the daemon is a detached process. Without the variable qrun looks for the manager
/// itself.
const NO_RUNTIME_DIR: (&str, &str) = ("XDG_RUNTIME_DIR", "/nonexistent");

/// The daemon is started by a `run` that waits already.
#[test]
fn the_daemon_and_the_jobs_of_a_waiting_run_are_stopped_as_usual() {
    let e = Env::new("stopinherit");
    let blocker = e.submit("test", "sleep 60");
    e.wait_for_state(&blocker, "Running");
    // The shell names the command that was stopped, so what this one prints must not stand in it as it is.
    let script =
        r#"for s in TERM INT HUP; do sh -c "kill -$s \$\$; echo sur''vived"; done; echo end"#;
    let mut c = e.stoppable(&["run", "-g", "test", "--", "sh", "-c", script]);
    // On Linux the daemon is then a descendant of this command.
    c.envs([NO_RUNTIME_DIR])
        .env_remove("DBUS_SESSION_BUS_ADDRESS");
    let mut run = Background::start(c);
    first_note(&mut run);
    e.stop_daemon();
    let o = run.output();
    assert_eq!(o.status.code(), Some(0), "{}{}", out(&o), err(&o));
    assert!(out(&o).contains("\nend\n"), "{}", out(&o));
    assert!(!out(&o).contains("survived"), "{}", out(&o));
    e.stop_daemon();
}

/// `notes` are those of a job that was queued and starts at once, and with `unread` the one on that task.
fn assert_notes(notes: &str, unread: Option<&str>) {
    let (first, rest) = notes.split_once('\n').unwrap();
    assert!(first.starts_with("qrun: queued task "), "{notes}");
    let Some(id) = unread else {
        return assert_eq!(rest, "", "{notes}");
    };
    let time = rest.strip_prefix(&format!("qrun: task {id}, the same command, finished "));
    let end = format!("s ago; qrun wait {id} prints its result\n");
    let time = time.and_then(|t| t.strip_suffix(&end));
    assert!(time.is_some_and(|t| t.parse::<f64>().is_ok()), "{notes}");
}

#[test]
fn a_result_that_nobody_has_read_is_named() {
    let e = Env::new("unread");
    let script = "echo hi; exit 3";
    let submit = |unread: Option<&str>| {
        let (id, notes) = e.notes(script);
        assert_notes(&notes, unread);
        e.wait_for_state(&id, "Done");
        id
    };
    let first = submit(None);
    let second = submit(Some(&first));

    // Another command, directory or group.
    let (_, notes) = e.notes("echo hi; exit 4");
    assert_notes(&notes, None);
    let home = e.home.to_str().unwrap();
    for other in [["-g", "test", "-C", home], ["-g", "other", "-C", "."]] {
        let args = [&["submit"], &other[..], &["--", "sh", "-c", script]].concat();
        assert_notes(&err(&e.qrun(&args)), None);
    }

    // `run` says it too, of the newest. Its own result has then been read, and is newer.
    let o = e.run(&[], &["sh", "-c", script]);
    assert_notes(&err(&o), Some(&second));
    let third = submit(None);

    // One that was cancelled before it ran is not newer: it never ran.
    let blocker = e.submit("test", "sleep 60");
    e.wait_for_state(&blocker, "Running");
    let (cancelled, notes) = e.notes(script);
    let (queued, rest) = notes.split_once('\n').unwrap();
    assert!(queued.ends_with(", 1 ahead"), "{notes}");
    assert_notes(&format!("qrun: queued task \n{rest}"), Some(&third));
    for id in [&cancelled, &blocker] {
        assert_eq!(e.qrun(&["cancel", id]).status.code(), Some(0));
    }
    let fourth = submit(Some(&third));
    submit(Some(&fourth));

    // The command that the line names prints the result.
    let o = e.qrun(&["wait", &fourth]);
    assert_eq!(o.status.code(), Some(3), "{}", err(&o));
    assert!(out(&o).starts_with("qrun: 1 line\nhi\n"), "{}", out(&o));
}

#[test]
fn submit_writes_its_note_before_the_id() {
    let e = Env::new("note");
    let path = e.home.join("both");
    let both = std::fs::File::create(&path).unwrap();
    let mut c = e.command();
    c.args(["submit", "-g", "test", "--", "true"])
        .stdout(both.try_clone().unwrap())
        .stderr(both);
    assert!(c.status().unwrap().success());
    let text = but_of_a_service(&std::fs::read_to_string(&path).unwrap());
    assert_eq!(text, "qrun: queued task 0 in group test\n0\n");
}

/// What only the tests of output that cannot be written need.
impl Env {
    /// Runs qrun after `set` has given it a stdout or stderr. What is not set is captured.
    fn qrun_with(&self, args: &[&str], set: impl FnOnce(&mut Command)) -> Output {
        let mut c = self.command();
        c.args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        set(&mut c);
        ended_in_time(c.spawn().unwrap(), &named(&c))
    }

    /// A file that `c` cannot write to, as on a full disk: it already has the size that `c` may give
    /// to a file. The daemon has to run, so that it does not get this limit too.
    fn full_file(&self, c: &mut Command) -> File {
        const MOST: u64 = 1 << 20;
        let mut file = File::create(self.home.join("full")).unwrap();
        file.seek(SeekFrom::Start(MOST)).unwrap();
        self.limit_files(c, MOST);
        file
    }

    /// No file that `c` writes to gets longer than this. The daemon has to run, as above.
    fn limit_files(&self, c: &mut Command, most: libc::rlim_t) {
        let limit = move || {
            let most = libc::rlimit {
                rlim_cur: most,
                rlim_max: most,
            };
            // SAFETY: both calls are allowed between fork and exec, and `most` outlives the second.
            let set = unsafe {
                libc::signal(libc::SIGXFSZ, libc::SIG_IGN);
                libc::setrlimit(libc::RLIMIT_FSIZE, &most)
            };
            if set == 0 {
                Ok(())
            } else {
                Err(std::io::Error::last_os_error())
            }
        };
        // SAFETY: `limit` allocates nothing and takes no lock.
        unsafe { c.pre_exec(limit) };
    }
}

/// The write end of a pipe whose reader is gone.
fn closed_pipe() -> Stdio {
    let (reader, writer) = std::io::pipe().unwrap();
    drop(reader);
    writer.into()
}

fn close_stdout(c: &mut Command) {
    c.stdout(closed_pipe());
}

fn close_stderr(c: &mut Command) {
    c.stderr(closed_pipe());
}

/// Two jobs with output, and their exit codes.
const JOBS: [(&str, i32); 2] = [("echo hi", 0), ("echo hi; exit 7", 7)];

#[test]
fn run_and_wait_keep_the_exit_code_when_stdout_is_closed() {
    let e = Env::new("gone-out");
    for (script, code) in JOBS {
        let run = ["run", "-g", "test", "--", "sh", "-c", script];
        let o = e.qrun_with(&run, close_stdout);
        assert_eq!(o.status.code(), Some(code), "{}", err(&o));
        let note = err(&o);
        assert!(note.starts_with("qrun: queued task "), "{note}");
        assert_eq!(note.lines().count(), 1, "{note}");

        let id = e.submit("test", script);
        for what in ["the first wait", "a wait for a saved result"] {
            let o = e.qrun_with(&["wait", &id], close_stdout);
            assert_eq!(
                (o.status.code(), err(&o)),
                (Some(code), "".into()),
                "{what}"
            );
        }
    }
}

#[test]
fn a_closed_stderr_ends_no_command() {
    let e = Env::new("gone-err");
    for (script, code) in JOBS {
        let run = ["run", "-g", "test", "--", "sh", "-c", script];
        let o = e.qrun_with(&run, close_stderr);
        assert_eq!(o.status.code(), Some(code), "{}", out(&o));
        assert!(out(&o).contains(&format!("(exit {code})")), "{}", out(&o));
    }

    let o = e.qrun_with(&["submit", "-g", "test", "--", "true"], close_stderr);
    assert_eq!(o.status.code(), Some(0));
    let id = out(&o).trim().to_string();
    assert_eq!(e.qrun(&["wait", &id]).status.code(), Some(0), "id {id:?}");

    // `log` says on stderr that the result is a saved one.
    let o = e.qrun_with(&["log", &id], close_stderr);
    assert_eq!(o.status.code(), Some(0));
    assert!(out(&o).ends_with(&format!("-{id}.log\n")), "{}", out(&o));

    let o = e.qrun_with(&["wait", "99"], close_stderr);
    assert_eq!(o.status.code(), Some(125), "the code of an error");
}

#[test]
fn the_other_commands_say_nothing_when_stdout_is_closed() {
    let e = Env::new("gone-rest");
    let submit = ["submit", "-g", "test", "--", "sleep", "60"];
    let o = e.qrun_with(&submit, close_stdout);
    let note = "qrun: queued task 0 in group test\n";
    assert_eq!((o.status.code(), err(&o)), (Some(0), note.into()));

    wait_for_states(&e, &["running"]);
    let rest: [&[&str]; 6] = [
        &["instructions"],
        &["status"],
        &["status", "--json"],
        &["log", "0"],
        &["log", "--print", "0"],
        &["cancel", "0"],
    ];
    for args in rest {
        if args == ["cancel", "0"] {
            assert_status(&e, "  ID", "nobody has seen the table yet");
        }
        let o = e.qrun_with(args, close_stdout);
        let note = match args[0] {
            "log" => still_running("0"),
            _ => String::new(),
        };
        assert_eq!((o.status.code(), err(&o)), (Some(0), note), "{args:?}");
    }
    let o = e.qrun_with(&["log", "--print", "0"], close_stdout);
    assert_eq!((o.status.code(), err(&o)), (Some(0), "".into()), "saved");
}

#[test]
fn output_that_cannot_be_written_is_one_line() {
    let e = Env::new("full");
    let full = |args: &[&str]| {
        e.qrun_with(args, |c| {
            let file = e.full_file(c);
            c.stdout(file);
        })
    };
    let line = |o: &Output| {
        let text = err(o);
        let own: Vec<_> = text
            .lines()
            .filter(|l| !l.contains(" queued task ") && !l.contains(" is still running; "))
            .collect();
        assert_eq!(own.len(), 1, "{text}");
        assert!(
            own[0].starts_with("qrun: cannot write to stdout: "),
            "{text}"
        );
    };
    for (script, code) in JOBS {
        let id = e.submit("test", script);
        for args in [
            &["wait", &id] as &[&str],
            &["wait", &id],
            &["run", "-g", "test", "--", "sh", "-c", script],
        ] {
            let o = full(args);
            assert_eq!(o.status.code(), Some(code), "{args:?}: {}", err(&o));
            line(&o);
        }
    }

    let o = full(&["submit", "-g", "test", "--", "sleep", "60"]);
    assert_eq!(o.status.code(), Some(125), "{}", err(&o));
    line(&o);
    let note = err(&o);
    let id = note.split(' ').nth(3).unwrap();
    wait_for_states(&e, &["running"]);
    for args in [
        &["instructions"] as &[&str],
        &["status"],
        &["status", "--json"],
        &["log", id],
        &["log", "--print", id],
        &["cancel", id],
    ] {
        // An empty log needs no room.
        let code = if args.contains(&"--print") { 0 } else { 125 };
        let o = full(args);
        assert_eq!(o.status.code(), Some(code), "{args:?}: {}", err(&o));
        if code != 0 {
            line(&o);
        }
    }
    let o = full(&["log", "--print", id]);
    assert_eq!(o.status.code(), Some(125), "saved: {}", err(&o));
    line(&o);
}

#[test]
fn a_note_that_cannot_be_written_loses_no_answer() {
    let e = Env::new("full-err");
    let full = |args: &[&str]| {
        e.qrun_with(args, |c| {
            let file = e.full_file(c);
            c.stderr(file);
        })
    };
    e.submit("test", "true"); // Starts the daemon.
    for (script, code) in JOBS {
        let o = full(&["run", "-g", "test", "--", "sh", "-c", script]);
        assert_eq!(o.status.code(), Some(code), "{}", out(&o));
        assert!(out(&o).contains(&format!("(exit {code})")), "{}", out(&o));
    }
    let o = full(&["submit", "-g", "test", "--", "true"]);
    assert_eq!(o.status.code(), Some(125));
    let id = out(&o).trim().to_string();
    assert_eq!(e.qrun(&["wait", &id]).status.code(), Some(0), "id {id:?}");
}

#[test]
fn caller_environment_reaches_the_job() {
    let e = Env::new("env");
    let o = Command::new(env!("CARGO_BIN_EXE_qrun"))
        .args([
            "run",
            "-g",
            e.group,
            "--",
            "sh",
            "-c",
            "echo target=$QRUN_TEST_VAR",
        ])
        .env("QRUN_HOME", &e.home)
        .env("QRUN_CONFIG", e.home.join("config.toml"))
        .env("QRUN_TEST_VAR", "/some/where")
        .output_in_time();
    assert!(out(&o).contains("target=/some/where"), "{}", out(&o));
}

/// Queue with the given config text. A bad config is found before a daemon is started: the directory is there, because
/// the command has locked it, but whoever starts a daemon puts its log there first.
fn run_with_config(name: &str, config: impl AsRef<[u8]>) -> Output {
    let e = Env::new(name);
    std::fs::write(e.home.join("config.toml"), config).unwrap();
    let o = e.qrun(&["run", "--", "true"]);
    let files = std::fs::read_dir(e.home.join("daemon")).unwrap();
    let files: Vec<_> = files.map(|f| f.unwrap().file_name()).collect();
    assert!(files.is_empty(), "a daemon was started: {files:?}");
    o
}

#[test]
fn config_syntax_error_is_one_line() {
    let o = run_with_config("syntax", "[groups]\ngpu = = 1\n");
    let err = String::from_utf8_lossy(&o.stderr);
    assert_eq!(o.status.code(), Some(125), "{err}");
    assert_eq!(out(&o), "");
    assert_eq!(err.lines().count(), 1, "{err}");
    assert!(err.starts_with("qrun: bad config: line 2: "), "{err}");
}

#[test]
fn config_bad_limit_is_one_line() {
    let o = run_with_config("limit", "[groups]\ngpu = 0\n");
    assert_eq!(o.status.code(), Some(125));
    assert_eq!(out(&o), "");
    assert_eq!(
        String::from_utf8_lossy(&o.stderr),
        "qrun: bad config: group gpu needs an integer limit >= 1\n"
    );
}

#[test]
fn config_that_cannot_be_read_is_one_line() {
    let o = run_with_config("unreadable", b"[groups]\n# \xff\n");
    let err = String::from_utf8_lossy(&o.stderr);
    assert_eq!(o.status.code(), Some(125), "{err}");
    assert_eq!(out(&o), "");
    assert_eq!(err.lines().count(), 1, "{err}");
    assert!(err.starts_with("qrun: bad config: cannot read "), "{err}");
}

/// As where the user's home folder may not be entered: the config lies there, and the queue too.
#[test]
fn a_closed_home_folder_is_a_daemon_that_cannot_be_reached() {
    let e = Env::new("closed-home");
    let closed = e.home.join("closed");
    std::fs::create_dir(&closed).unwrap();
    std::fs::set_permissions(&closed, PermissionsExt::from_mode(0o000)).unwrap();
    let o = e
        .command()
        .args(["run", "--", "true"])
        .env("QRUN_HOME", closed.join("q"))
        .env("QRUN_CONFIG", closed.join("config.toml"))
        .output()
        .unwrap();
    std::fs::set_permissions(&closed, PermissionsExt::from_mode(0o700)).unwrap();
    let err = err(&o);
    assert_eq!(o.status.code(), Some(125), "{err}");
    assert_eq!(out(&o), "");
    assert_eq!(err.lines().count(), 1, "{err}");
    assert!(err.contains("cannot lock "), "{err}");
    // No log, because there is none.
    let end = "(os error 13); give this user access, or set QRUN_HOME to a folder where it can write, and QRUN_CONFIG to \
               a file in it: that is a queue of its own\n";
    assert!(err.ends_with(end), "{err}");
}

/// `make` ends with 2 whenever a target fails.
#[test]
fn only_a_job_ends_with_2() {
    let e = Env::new("only-jobs-2");
    let o = e.run(&[], &["sh", "-c", "exit 2"]);
    assert_eq!(o.status.code(), Some(2), "{}", err(&o));
    assert!(out(&o).contains(" failed (exit 2), "), "{}", out(&o));

    let mut c = e.command();
    c.args(["run", "--", "sh", "-c", "exit 2"]);
    let o = c.env("QRUN_HOME", "/dev/null/q").output().unwrap();
    assert_one_error_line(&o, 125);
}

#[test]
fn config_groups_not_a_table_is_one_line() {
    let o = run_with_config("not-table", "groups = 3\n");
    assert_eq!(o.status.code(), Some(125));
    assert_eq!(out(&o), "");
    assert_eq!(
        String::from_utf8_lossy(&o.stderr),
        "qrun: bad config: groups must be a table\n"
    );
}

#[test]
fn missing_config_is_not_an_error() {
    let e = Env::new("no-config");
    std::fs::remove_file(e.home.join("config.toml")).unwrap();
    let o = e.run(&[], &["true"]);
    let err = String::from_utf8_lossy(&o.stderr);
    assert_eq!(o.status.code(), Some(0), "{err}");
    assert!(!err.contains("bad config"), "{err}");
}

/// What the tests of a group's limit need.
impl Env {
    /// Write the config file: `limits` is what follows `[groups]`.
    fn set_limits(&self, limits: &str) {
        let text = format!("[groups]\n{limits}\n");
        std::fs::write(self.home.join("config.toml"), text).unwrap();
    }

    /// The limit that the daemon holds. Its `state.json` can be behind.
    fn limit(&self, group: &str) -> usize {
        match self.ask_daemon(Request::Status) {
            Response::Status(state) => state.groups[group].parallel_tasks,
            other => panic!("{other:?}"),
        }
    }
}

#[test]
fn the_config_sets_the_limit_of_an_existing_group() {
    let e = Env::new("relimit");
    let o = e.run(&[], &["true"]);
    assert_eq!(o.status.code(), Some(0), "{}", err(&o));
    assert_eq!(e.limit("test"), 1);

    e.set_limits("test = 3");
    let o = e.run(&[], &["true"]);
    assert_eq!(o.status.code(), Some(0), "{}", err(&o));
    assert_eq!(err(&o).lines().count(), 1, "{}", err(&o));
    assert!(err(&o).starts_with("qrun: queued task "), "{}", err(&o));
    assert_eq!(e.limit("test"), 3);

    // Lowered below the number of running jobs: they go on.
    let submit = |script: &str| e.qrun(&["submit", "-g", "test", "--", "sh", "-c", script]);
    let ids = ["sleep 60", "sleep 61"].map(|script| out(&submit(script)).trim().to_string());
    let running = || {
        ids.iter()
            .all(|id| e.task_state(id).as_deref() == Some("Running"))
    };
    assert!(within_10s(running), "two jobs run");
    e.set_limits("test = 1");
    let o = submit("true");
    assert_eq!(o.status.code(), Some(0), "{}", err(&o));
    let id = out(&o).trim().to_string();
    let note = format!("qrun: queued task {id} in group test, 2 ahead\n");
    assert_eq!(err(&o), note);
    assert_eq!(e.limit("test"), 1);
    assert!(running(), "{}", e.state()["tasks"]);

    // Attached to an identical job.
    e.set_limits("test = 2");
    let o = submit("sleep 60");
    assert_eq!(out(&o).trim(), ids[0], "{}", err(&o));
    assert_eq!(err(&o).lines().count(), 1, "{}", err(&o));
    assert!(err(&o).contains("attached to task "), "{}", err(&o));
    assert_eq!(e.limit("test"), 2);
}

#[test]
fn a_group_that_is_not_in_the_config_gets_limit_1() {
    let e = Env::new("unlisted");
    for group in ["other", "heavy"] {
        e.submit(group, "true");
        // 0 is no limit at all.
        for limit in [4, 0] {
            e.ask_daemon(Request::Parallel(ParallelRequest {
                parallel_tasks: limit,
                group: group.into(),
            }));
            assert_eq!(e.limit(group), limit);
            e.submit(group, &format!("true {limit}"));
            assert_eq!(e.limit(group), 1);
        }
    }
}

#[test]
fn a_limit_that_cannot_be_set_is_one_line_and_queues_nothing() {
    for command in ["run", "submit"] {
        let e = Arc::new(Env::new(&format!("no-{command}")));
        let o = e.run(&[], &["true"]);
        assert_eq!(o.status.code(), Some(0), "{}", err(&o));
        e.set_limits("test = 2");
        // The group goes away just before its limit is set.
        let env = Arc::downgrade(&e);
        let called = e.before_request("Parallel", move || {
            let remove = GroupRequest::Remove("test".into());
            env.upgrade().unwrap().ask_daemon(remove.into());
        });
        let o = e.qrun(&[command, "-g", "test", "--", "true"]);
        assert!(*called.lock().unwrap(), "{command}: no limit was set");
        assert_one_error_line(&o, 125);
        assert_eq!(e.state()["tasks"], serde_json::json!({}), "{command}");
    }
}

/// Jobs that were queued when the daemon stopped wait in a paused group. They go on under the limit
/// of the config, not under the one that the group had.
#[test]
fn a_limit_is_set_before_a_paused_group_goes_on() {
    let e = Env::new("resume");
    e.set_limits("test = 2");
    let o = e.run(&[], &["true"]);
    assert_eq!(o.status.code(), Some(0), "{}", err(&o));
    e.ask_daemon(Request::Pause(PauseRequest {
        tasks: TaskSelection::Group("test".into()),
        wait: true,
    }));
    // `mkdir` fails if the other job is between its `mkdir` and its `rmdir`.
    let busy = e.home.join("busy");
    let job = format!("mkdir '{0}' && sleep 0.5 && rmdir '{0}'", busy.display());
    for _ in 0..2 {
        e.ask_daemon(Request::Add(AddRequest {
            command: job.clone(),
            path: e.home.clone(),
            envs: own_variables().collect(),
            group: "test".into(),
            ..AddRequest::default()
        }));
    }
    e.set_limits("test = 1");
    // Time for the daemon to start both jobs, if the group is no longer paused by then.
    let called = e.before_request("Parallel", || std::thread::sleep(Duration::from_secs(1)));
    e.submit("test", "true");
    assert!(*called.lock().unwrap(), "no limit was set");
    for id in ["0", "1"] {
        let o = e.qrun(&["wait", id]);
        assert_eq!(o.status.code(), Some(0), "{}{}", out(&o), err(&o));
    }
}

/// The daemon starts the job with the lowest of its own ids first, and the id 0 has become free here.
#[test]
fn jobs_start_in_the_order_in_which_they_were_queued() {
    let e = Env::new("order");
    let collected = e.submit("other", "true");
    let mut ids = vec![e.submit("test", &e.until("go"))];
    let submit = |name: &str| {
        e.submit(
            "test",
            &format!("echo {name} >> {}/order", e.home.display()),
        )
    };
    ids.extend(["first", "second"].map(submit));
    e.assert_wait(&collected, 0, "");
    assert_eq!(e.state()["tasks"].get("0"), None);
    ids.push(submit("third"));
    e.make("go");
    for id in ids {
        e.assert_wait(&id, 0, "");
    }
    let order = std::fs::read_to_string(e.home.join("order")).unwrap();
    assert_eq!(order, "first\nsecond\nthird\n");
}

#[test]
fn a_bad_config_stops_only_the_commands_that_queue() {
    let e = Env::new("badconf");
    let done = e.job("echo hi");
    assert!(done.contains("\nhi\n"), "{done}");
    let running = e.submit("test", "sleep 60");
    e.set_limits("test = 0");
    for args in [
        &["status"][..],
        &["wait", "0"],
        &["log", "--print", "0"],
        &["cancel", &running],
    ] {
        let o = e.qrun(args);
        assert_eq!((o.status.code(), err(&o)), (Some(0), "".into()), "{args:?}");
    }
    for command in ["run", "submit"] {
        let o = e.qrun(&[command, "--", "true"]);
        assert_one_error_line(&o, 125);
        assert!(err(&o).starts_with("qrun: bad config: "), "{}", err(&o));
    }
    assert_eq!(e.last_id(), running);
}

#[test]
fn daemon_is_hidden_from_help() {
    let o = Command::new(env!("CARGO_BIN_EXE_qrun"))
        .arg("--help")
        .output()
        .unwrap();
    assert!(out(&o).contains("cancel"), "{}", out(&o));
    assert!(!out(&o).contains("daemon"), "{}", out(&o));
}

/// Every command that needs the queue starts the daemon and says nothing about it.
#[test]
fn every_command_starts_the_daemon() {
    let e = Env::new("start");
    let run = ["run", "--", "echo", "hi"];
    let submit = ["submit", "--", "true"];
    let cases: [(&[&str], i32, &str, &str); 6] = [
        (
            &run,
            0,
            "qrun: 1 line\nhi\nqrun: task 0 ok (exit 0), ",
            "qrun: queued task 0 in group heavy\n",
        ),
        (&submit, 0, "1\n", "qrun: queued task 1 in group heavy\n"),
        (&["status"], 0, "", ""),
        (
            &["wait", "77"],
            125,
            "",
            "qrun: task 77 is gone (cancelled or already removed?)\n",
        ),
        (&["log", "77"], 125, "", "qrun: no log for task 77\n"),
        (&["cancel", "77"], 125, "", "qrun: no task 77\n"),
    ];
    for (args, code, stdout, stderr) in cases {
        assert_eq!(e.daemon_pid(), None, "before {args:?}");
        let o = e.qrun(args);
        assert_eq!(o.status.code(), Some(code), "{args:?}: {}", err(&o));
        assert!(out(&o).starts_with(stdout), "{args:?}: {}", out(&o));
        assert_eq!(err(&o), stderr, "{args:?}");
        e.stop_daemon();
    }
}

const TABLE: &str = "  ID GROUP ";
const EMPTY: &str = "qrun: queue empty\n";

/// Runs `status` and checks that it prints something that starts with `start`.
fn assert_status(e: &Env, start: &str, why: &str) {
    let o = e.qrun(&["status"]);
    assert_eq!(o.status.code(), Some(0), "{why}: {}", err(&o));
    assert_eq!(err(&o), "", "{why}");
    assert!(out(&o).starts_with(start), "{why}: {}", out(&o));
}

/// Runs `status` and checks that it prints only the line for a repeated check, with these counts.
fn assert_repeat(e: &Env, counts: &str, why: &str) {
    let o = e.qrun(&["status"]);
    assert_eq!(o.status.code(), Some(0), "{why}: {}", err(&o));
    assert_eq!(err(&o), "", "{why}");
    let text = out(&o);
    let ago = text
        .strip_prefix(&format!("qrun: {counts}, no change since "))
        .and_then(|t| t.strip_suffix(" ago; do not poll, a wait returns when its task is done\n"))
        .unwrap_or_else(|| panic!("{why}: {text}"));
    assert!(ago.ends_with('s') && !ago.contains(' '), "{why}: {text}");
}

/// `--json`, because that does not count as a check.
fn wait_for_states(e: &Env, states: &[&str]) {
    let mut last = String::new();
    let ok = within_10s(|| {
        last = out(&e.qrun(&["status", "--json"]));
        let v: Value = serde_json::from_str(&last).unwrap();
        let now: Vec<_> = v.as_array().unwrap().iter().map(|t| &t["state"]).collect();
        now == states
    });
    assert!(ok, "not {states:?}: {last}");
}

#[test]
fn status_says_no_change_until_a_task_changes() {
    let e = Env::new("repeat");
    let go = e.home.join("go");
    let script = format!("until [ -e '{}' ]; do sleep 0.1; done", go.display());
    e.submit("test", &script);
    wait_for_states(&e, &["running"]);
    assert_status(&e, TABLE, "first call");
    assert_repeat(&e, "1 running", "second call");
    assert_repeat(&e, "1 running", "third call");

    let second = e.submit("test", "sleep 60");
    let third = e.submit("test", "sleep 61");
    assert_status(&e, TABLE, "tasks added");
    assert_repeat(&e, "1 running, 2 queued", "after tasks were added");

    e.qrun(&["cancel", &third]);
    wait_for_states(&e, &["running", "queued"]);
    assert_status(&e, TABLE, "a task cancelled");
    assert_repeat(&e, "1 running, 1 queued", "after a task was cancelled");

    std::fs::write(&go, "").unwrap();
    wait_for_states(&e, &["running"]);
    assert_status(&e, TABLE, "a task finished and the next one started");
    assert_repeat(&e, "1 running", "after a task finished");

    // The same task in another state.
    let file = e.home.join("status-last");
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(text.contains("\"running\""), "{text}");
    std::fs::write(&file, text.replace("\"running\"", "\"queued\"")).unwrap();
    assert_status(&e, TABLE, "a task changed its state");
    assert_repeat(&e, "1 running", "after a task changed its state");

    e.qrun(&["cancel", &second]);
    wait_for_states(&e, &[]);
    assert_status(&e, EMPTY, "no task left");
    assert_repeat(&e, "queue empty", "after the last task");
}

#[test]
fn status_has_one_line_for_a_command_with_newlines() {
    let e = Env::new("newlines");
    let script = "echo one\necho two\nsleep 60";
    let id = e.submit("test", script);
    let o = e.qrun(&["status"]);
    let table = out(&o);
    assert_eq!(table.lines().count(), 2, "{table}");
    let end = " sh -c 'echo one echo two sleep 60'\n";
    assert!(table.ends_with(end), "{table}");
    let json: Value = serde_json::from_str(&out(&e.qrun(&["status", "--json"]))).unwrap();
    assert_eq!(json[0]["command"], format!("sh -c '{script}'"));
    assert_eq!(e.qrun(&["cancel", &id]).status.code(), Some(0));
}

/// What qrun itself prints for a call, stdout and stderr, in which no code for the terminal is left.
fn without_codes(o: &Output) -> String {
    let text = out(o) + &err(o);
    let code = |c: char| c.is_control() && c != '\n';
    assert!(!text.contains(code), "{text:?}");
    text
}

/// Each name has an ESC, a DEL and a code that begins with one character of its own (C1).
#[test]
fn no_code_in_a_name_or_a_command_reaches_the_terminal() {
    let e = Env::new("codes");
    let codes = "\u{1b}[31m\u{7f}\u{9b}2J\tz";
    let shown = " [31m  2J z";
    let project = format!("p{codes}");
    e.folder(&project);
    e.repository(&project);
    let folder = e.folder(&format!("{project}/d{codes}"));
    let dir = folder.to_str().unwrap();
    let group = format!("g{codes}");
    let submit = |dir: &str, command: &[&str]| {
        let start = ["submit", "-g", &group, "-C", dir, "--"];
        e.qrun(&[&start, command].concat())
    };

    // `sleep` itself would refuse the codes, and end.
    let o = submit(dir, &["sh", "-c", "sleep 60", codes]);
    let note = without_codes(&o);
    assert!(note.contains(&format!("in group g{shown}\n")), "{note}");
    // Its directory is gone when its turn comes.
    let gone = e.folder(&format!("gone{codes}"));
    without_codes(&submit(gone.to_str().unwrap(), &["true", codes]));
    std::fs::remove_dir(&gone).unwrap();

    let table = without_codes(&e.qrun(&["status"]));
    assert_eq!(table.lines().count(), 3, "{table}");
    let line = table.lines().nth(1).unwrap();
    // Cut for 80 columns.
    let row = format!(" p [31m  2… ./…m  2J z sh -c 'sleep 60' '{shown}'");
    assert!(line.contains(" g [31m … "), "{table}");
    assert!(line.ends_with(&row), "{table}");
    let json: Value = serde_json::from_str(&out(&e.qrun(&["status", "--json"]))).unwrap();
    assert_eq!(json[0]["group"], group);
    assert_eq!(json[0]["dir"], dir);
    assert_eq!(json[0]["command"], format!("sh -c 'sleep 60' '{codes}'"));

    without_codes(&e.qrun(&["cancel", "0"]));
    let command = format!(": sh -c 'sleep 60' '{shown}'\n");
    let saved = without_codes(&e.qrun(&["wait", "0"]));
    assert!(saved.contains(&command), "{saved}");
    let start = format!("/gone{shown}: No such file or directory\n");
    let reason = |o: &Output| {
        let text = without_codes(o);
        assert!(text.contains(&start), "{text}");
    };
    reason(&e.qrun(&["wait", "1"]));
    reason(&e.qrun(&["wait", "1"]));

    // Errors that repeat a name.
    let bad = without_codes(&submit(&format!("{dir}/none"), &["true"]));
    assert!(bad.contains(&format!("/d{shown}/none: ")), "{bad}");
    let config = "[groups]\n\"a\\u001b[31m\\u007f\\u009b\" = 0\n";
    std::fs::write(e.home.join("config.toml"), config).unwrap();
    let bad = without_codes(&submit(dir, &["true"]));
    assert!(bad.contains("group a [31m   needs an integer"), "{bad}");
}

/// A call answered with the one line does not count, so the table comes back after 5 minutes.
#[test]
fn status_prints_the_table_again_after_five_minutes() {
    let e = Env::new("window");
    e.submit("test", "sleep 60");
    wait_for_states(&e, &["running"]);
    assert_status(&e, TABLE, "first call");
    let file = e.home.join("status-last");
    let shown_before = |secs: i64| {
        let text = std::fs::read_to_string(&file).unwrap();
        let mut v: Value = serde_json::from_str(&text).unwrap();
        let at = chrono::Utc::now() - chrono::TimeDelta::seconds(secs);
        v["shown_at"] = at.to_rfc3339().into();
        std::fs::write(&file, v.to_string()).unwrap();
    };
    shown_before(200);
    let text = std::fs::read_to_string(&file).unwrap();
    let o = out(&e.qrun(&["status"]));
    assert!(o.starts_with("qrun: 1 running, no change since 3m2"), "{o}");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), text);
    shown_before(300);
    assert_status(&e, TABLE, "5 minutes later");
    assert_repeat(&e, "1 running", "after the table came back");
}

#[test]
fn status_of_an_empty_queue_is_not_repeated() {
    let e = Env::new("empty");
    assert_status(&e, EMPTY, "first call");
    assert_repeat(&e, "queue empty", "second call");
}

#[test]
fn status_json_is_always_full_and_does_not_count() {
    let e = Env::new("json");
    e.submit("test", "sleep 60");
    wait_for_states(&e, &["running"]);
    assert!(!e.home.join("status-last").exists());
    assert_status(&e, TABLE, "after --json");
    assert_repeat(&e, "1 running", "second call");
    for _ in 0..2 {
        let v: Value = serde_json::from_str(&out(&e.qrun(&["status", "--json"]))).unwrap();
        assert_eq!(v[0]["command"], "sh -c 'sleep 60'");
    }
    assert_repeat(&e, "1 running", "after more --json");
}

#[test]
fn status_prints_the_table_if_the_last_answer_cannot_be_read() {
    let e = Env::new("last");
    let file = e.home.join("status-last");
    assert_status(&e, EMPTY, "first call");
    assert_repeat(&e, "queue empty", "second call");
    std::fs::remove_file(&file).unwrap();
    assert_status(&e, EMPTY, "no file");
    for text in [&b""[..], b"{", b"{}", b"[1]", b"\xff\xfe"] {
        std::fs::write(&file, text).unwrap();
        assert_status(&e, EMPTY, &format!("{text:?}"));
        assert_repeat(&e, "queue empty", &format!("after {text:?}"));
    }
    // It cannot be written either, and nothing is said about that.
    std::fs::remove_file(&file).unwrap();
    std::fs::create_dir(&file).unwrap();
    assert_status(&e, EMPTY, "a directory in the way");
    assert_status(&e, EMPTY, "still in the way");
}

#[test]
fn the_table_has_a_line_for_each_task_and_the_json_all_of_it() {
    let e = Env::new("table");
    let home = e.home.canonicalize().unwrap();
    let far = home.join("a-directory-with-a-long-name");
    std::fs::create_dir(&far).unwrap();
    let long = "sleep 60 # 0123456789012345678901234567890123456789012345";
    for (group, dir, cmd) in [
        ("test", &home, &["sleep", "60"][..]),
        ("test", &far, &["sh", "-c", long]),
        ("a-long-name", &home, &["sleep", "61"]),
        ("other", &home, &["sleep", "62"]),
    ] {
        let dir = dir.to_str().unwrap();
        let args = [&["submit", "-g", group, "-C", dir, "--"], cmd].concat();
        assert_eq!(e.qrun(&args).status.code(), Some(0));
    }
    // By somebody else's pueue.
    e.wait_for_state("3", "Running");
    let tasks = TaskSelection::TaskIds(vec![3]);
    e.ask_daemon(PauseRequest { tasks, wait: false }.into());
    e.ask_daemon(Request::Add(AddRequest {
        command: "true".into(),
        path: home.clone(),
        group: "default".into(),
        stashed: true,
        ..AddRequest::default()
    }));
    let states = ["running", "queued", "running", "paused", "stashed"];
    wait_for_states(&e, &states);
    std::thread::sleep(Duration::from_millis(1100));

    let o = e.qrun_with(&["status"], |c| {
        c.env("HOME", &home);
    });
    let table = out(&o);
    let mut lines = table.lines();
    let header = lines.next().unwrap();
    let names: Vec<_> = header.split_whitespace().collect();
    let expected = [
        "ID", "GROUP", "STATE", "WAITED", "RAN", "PROJECT", "DIR", "COMMAND",
    ];
    assert_eq!(names, expected);
    // A time is only said to be there, or to be more than the second that has passed.
    let seconds = |time: &str| time.strip_suffix('s').unwrap().parse::<f64>().unwrap();
    let time = |time: &str| match time {
        "-" => "-",
        time if seconds(time) >= 1.0 => "long",
        _ => "short",
    };
    let rows: Vec<String> = lines
        .map(|line| {
            let mut words: Vec<&str> = line.split_whitespace().collect();
            words[3] = if words[2] == "queued" {
                time(words[3])
            } else {
                ""
            };
            words[4] = time(words[4]);
            words.join(" ")
        })
        .collect();
    let expected = [
        "0 test running  long - ~ sleep 60",
        "1 test queued long - - …long-name sh -c 'sleep 60 # 01234567890123456789012345678901234567890…",
        "2 a-long-… running  long - ~ sleep 61",
        "3 other paused  long - ~ sleep 62",
        "1000000004 default stashed  - - ~ true",
    ];
    assert_eq!(rows, expected, "{table}");

    let o = e.qrun(&["status", "--json"]);
    let mut json: Value = serde_json::from_slice(&o.stdout).unwrap();
    for (task, state) in json.as_array_mut().unwrap().iter_mut().zip(states) {
        let task = task.as_object_mut().unwrap();
        let [waited, ran] = ["waited_s", "ran_s"].map(|k| task.remove(k).unwrap());
        let [waited, ran] = [waited, ran].map(|v| v.as_f64().unwrap() >= 1.0);
        assert!(waited || state != "queued", "{state}");
        assert_eq!(ran, ["running", "paused"].contains(&state), "{state}");
    }
    let (home, far) = (home.to_str().unwrap(), far.to_str().unwrap());
    let task = |id: u64, group: &str, state: &str, dir: &str, command: &str| {
        serde_json::json!({
            "id": id, "group": group, "state": state, "dir": dir, "command": command,
        })
    };
    let expected = [
        task(0, "test", "running", home, "sleep 60"),
        task(1, "test", "queued", far, &format!("sh -c '{long}'")),
        task(2, "a-long-name", "running", home, "sleep 61"),
        task(3, "other", "paused", home, "sleep 62"),
        task(1000000004, "default", "stashed", home, "true"),
    ];
    assert_eq!(json, Value::from(expected.to_vec()));
}

/// What only the tests of the projects in the table need.
impl Env {
    fn folder(&self, name: &str) -> PathBuf {
        let folder = self.home.join(name);
        std::fs::create_dir_all(&folder).unwrap();
        folder.canonicalize().unwrap()
    }

    /// Run git in a folder of this test, without the settings of this machine.
    fn git(&self, folder: &str, args: &[&str]) {
        let mut c = Command::new("git");
        for (name, _) in std::env::vars_os() {
            if name.to_string_lossy().starts_with("GIT_") {
                c.env_remove(name);
            }
        }
        for name in ["GIT_CONFIG_GLOBAL", "GIT_CONFIG_SYSTEM"] {
            c.env(name, "/dev/null");
        }
        c.current_dir(self.folder(folder));
        c.args(["-c", "user.name=a", "-c", "user.email=a", "-c"]);
        // Else a commit leaves a process behind that launchd inherits. In a job, macOS then takes the group of the
        // tests for orphaned, and hangs up all of it if another test has just stopped something in it.
        c.args(["maintenance.auto=false", "-c"]);
        c.arg("protocol.file.allow=always").args(args);
        let o = c.output_in_time();
        assert!(o.status.success(), "git {args:?}: {}", err(&o));
    }

    /// A repository with one commit.
    fn repository(&self, folder: &str) {
        self.git(folder, &["init", "-q"]);
        self.git(folder, &["commit", "-q", "--allow-empty", "-m", "first"]);
    }

    fn submit_in(&self, folder: &Path, command: &[&str]) -> String {
        let start = ["submit", "-g", "test", "-C", folder.to_str().unwrap(), "--"];
        let o = self.qrun(&[&start, command].concat());
        assert_eq!(o.status.code(), Some(0), "{}", err(&o));
        out(&o).trim().to_string()
    }

    /// The project and the directory of each task, as the table shows them.
    fn places(&self) -> Vec<String> {
        // So that it is no repeated check.
        let _ = std::fs::remove_file(self.home.join("status-last"));
        let table = out(&self.qrun(&["status"]));
        let words = |l: &str| l.split_whitespace().map(String::from).collect::<Vec<_>>();
        let lines = table.lines().skip(1).map(words);
        lines.map(|words| words[5..7].join(" ")).collect()
    }
}

#[test]
fn the_table_names_the_project_of_a_job_wherever_it_runs() {
    let e = Env::new("project");
    e.repository("shop");
    let worktree = |of: &str, path: &str| e.git(of, &["worktree", "add", "-q", path]);
    worktree("shop", ".loop/worktrees/login");
    worktree("shop", ".claude/worktrees/cart");
    worktree("shop", "../beside");
    e.folder("ab12");
    worktree("shop", "../ab12/shop");
    e.git("", &["clone", "-q", "--bare", "shop", "store.git"]);
    worktree("store.git", "../store-fix");
    e.git("", &["clone", "-q", "--bare", "shop", "hidden/.bare"]);
    std::fs::write(e.home.join("hidden/.git"), "gitdir: ./.bare\n").unwrap();
    worktree("hidden", "tree");
    e.git(
        "",
        &["init", "-q", "--separate-git-dir", "apart.git", "own"],
    );
    // No submodule: this folder `modules` is not in one of git.
    e.folder("modules");
    let inner = ["init", "-q", "--separate-git-dir", "modules/inner.git"];
    e.git("", &[&inner[..], &["shop/inner"]].concat());
    // A submodule belongs to the project that it is in.
    e.repository("super");
    e.git("super", &["submodule", "--quiet", "add", "../shop", "lib"]);
    e.git("super", &["commit", "-q", "-m", "second"]);
    worktree("super", "../superfix");
    e.git("superfix", &["submodule", "--quiet", "update", "--init"]);

    let expected = [
        ("shop", "shop ."),
        ("shop/src/a", "shop ./src/a"),
        ("shop/.loop/worktrees/login", "shop login"),
        ("shop/.loop/worktrees/login/src", "shop login/src"),
        ("shop/.claude/worktrees/cart", "shop cart"),
        ("beside", "shop beside"),
        ("ab12/shop", "shop ab12/shop"),
        ("store-fix", "store store-fix"),
        ("hidden", "hidden ."),
        ("hidden/tree/src", "hidden tree/src"),
        ("own/src", "own ./src"),
        ("shop/inner/src", "inner ./src"),
        ("super/lib", "super ./lib"),
        ("superfix/lib", "super superfix/lib"),
    ];
    for (folder, _) in expected {
        e.submit_in(&e.folder(folder), &["sleep", "60"]);
    }
    assert_eq!(e.places(), expected.map(|(_, place)| place));
    let json = out(&e.qrun(&["status", "--json"]));
    let json: Value = serde_json::from_str(&json).unwrap();
    let mut fields: Vec<_> = json[0].as_object().unwrap().keys().collect();
    fields.sort();
    let all = [
        "command", "dir", "group", "id", "ran_s", "state", "waited_s",
    ];
    assert_eq!(fields, all);
}

#[test]
fn a_job_outside_a_project_shows_its_directory() {
    let e = Env::new("noproj");
    e.folder("empty/.git");
    e.folder("wrong");
    std::fs::write(e.home.join("wrong/.git"), "no path\n").unwrap();
    e.folder("away");
    std::fs::write(e.home.join("away/.git"), "gitdir: /no/such/place\n").unwrap();
    e.folder("pipe");
    make_pipe(&e.home.join("pipe/.git"));
    // The repository of this worktree has been deleted.
    e.repository("gone");
    e.git("gone", &["worktree", "add", "-q", "../left"]);
    std::fs::remove_dir_all(e.home.join("gone")).unwrap();
    e.folder("plain");
    let names = ["empty", "wrong", "away", "pipe", "left", "plain"];
    for name in names {
        e.submit_in(&e.folder(name), &["sleep", "60"]);
    }
    let places = e.places();
    assert_eq!(places.len(), names.len());
    for (place, name) in places.iter().zip(names) {
        let cut = place.starts_with("- …") && place.ends_with(&format!("/{name}"));
        assert!(cut, "{name}: {place}");
    }
}

/// So nothing in it is read by `status`, which could wait for a network drive that does not answer.
#[test]
fn a_job_keeps_its_project_when_the_folder_is_gone() {
    let e = Env::new("projgone");
    e.repository("shop");
    e.git("shop", &["worktree", "add", "-q", "../login"]);
    let first = e.submit_in(&e.folder("login"), &["sleep", "60"]);
    let second = e.submit_in(&e.folder("login"), &["sleep", "61"]);
    // Without its folder it would not start.
    e.wait_for_state(&first, "Running");
    for folder in ["shop", "login"] {
        std::fs::remove_dir_all(e.home.join(folder)).unwrap();
    }
    assert_eq!(e.places(), ["shop login", "shop login"]);

    let files = || {
        std::fs::read_dir(e.daemon_file("projects"))
            .unwrap()
            .count()
    };
    assert_eq!(files(), 2);
    assert_eq!(e.qrun(&["cancel", &second]).status.code(), Some(0));
    assert_eq!(files(), 1, "cancelled");
    // An older qrun leaves the file when it collects a task.
    std::fs::write(e.daemon_file("projects").join("999"), "{}").unwrap();
    let o = e.qrun(&["run", "-g", "other", "--", "true"]);
    assert_eq!(o.status.code(), Some(0), "{}", err(&o));
    let left = e.daemon_file("projects").join(&first);
    assert!(left.exists() && files() == 1, "a job has ended");
}

/// Without the file of the task: an older qrun has queued it.
#[test]
fn a_job_of_an_older_qrun_gets_its_project_when_somebody_attaches() {
    let e = Env::new("projold");
    e.repository("shop");
    let shop = e.folder("shop");
    let id = e.submit_in(&shop, &["sleep", "60"]);
    let file = e.daemon_file("projects").join(&id);
    for text in [None, Some(""), Some("{}")] {
        match text {
            None => std::fs::remove_file(&file).unwrap(),
            Some(text) => std::fs::write(&file, text).unwrap(),
        }
        let places = e.places();
        assert!(places[0].starts_with("- …"), "{text:?}: {places:?}");
        assert_eq!(e.submit_in(&shop, &["sleep", "60"]), id);
        assert_eq!(e.places(), ["shop ."], "{text:?}");
    }
}

#[test]
fn the_table_shows_the_command_and_the_mark_in_80_columns() {
    let e = Env::new("projfit");
    e.repository("shop");
    let long = "2026-12-27-a-long-name-of-a-worktree";
    for name in [long, "2026-12-27-a-long-name-of-another"] {
        let path = format!(".loop/worktrees/{name}");
        e.git("shop", &["worktree", "add", "-q", &path]);
        let folder = e.folder(&format!("shop/{path}/src"));
        e.submit_in(folder.parent().unwrap(), &["sleep", "60.25"]);
        e.submit_in(&folder, &["sleep", "60.5"]);
    }
    let mut w = Window::open(&e, 12, 80);
    w.until_tasks(&["running", "queued", "queued", "queued"]);
    let ends = |now: &[&str], ends: [&str; 4]| {
        now.len() == 6 && now[2..].iter().zip(ends).all(|(l, end)| l.ends_with(end))
    };
    let whole = [
        " shop    a-l…f-a-worktree sleep 60.25",
        " shop    a-l…a-worktree/… sleep 60.5",
        " shop    a-l…e-of-another sleep 60.25",
        " shop    a-l…of-another/… sleep 60.5",
    ];
    assert!(ends(&w.screen.text(), whole), "{:?}", w.screen.text());

    let wait = Background::start(e.stoppable(&["wait", "3"]));
    let waits = || std::fs::read(e.daemon_file("waited").join("3")).is_ok_and(|t| !t.is_empty());
    assert!(within_10s(waits), "it does not wait");
    wait.stop(KILL);
    // The directory gives way to the mark.
    let marked = [
        " shop    a-l…rktree sleep 60.25",
        " shop    a-l…tree/… sleep 60.5",
        " shop    a-l…nother sleep 60.25",
        " shop    a-l…ther/… (nobody waits) sleep 60.5",
    ];
    w.until("the mark", |now| now.len() == 6 && now[5].contains(MARK));
    assert!(ends(&w.screen.text(), marked), "{:?}", w.screen.text());

    // More of the directory is seen where there is room, also in what `status` itself prints.
    w.resize(12, 160);
    let first = format!(" shop    {long}     sleep 60.25");
    w.until("room", |now| now.len() == 6 && now[2].ends_with(&first));
}

/// They are named after branches, with a folder for the part before the slash.
#[test]
fn worktrees_with_the_same_folder_name_differ_in_the_table() {
    let e = Env::new("projsame");
    e.repository("shop");
    let submit = |name: &str, below: &str| {
        let path = format!("wt/{name}");
        if !e.home.join(&path).exists() {
            let to = format!("../{path}");
            e.git("shop", &["worktree", "add", "-q", "-b", name, &to]);
        }
        e.submit_in(&e.folder(&format!("{path}{below}")), &["sleep", "60"])
    };
    submit("feature/login", "");
    submit("feature/login", "/src/api");
    submit("bugfix/login", "");
    submit("bugfix/login", "/src/api");
    submit("add-payment-page/cart", "");
    let last = submit("fix-payment-page/cart", "");
    // 80 columns, because `places` has no terminal.
    let places = [
        "shop feature/login",
        "shop feature/login/…",
        "shop bugfix/login",
        "shop bugfix/login/…",
        "shop add…yment-page/…",
        "shop fix…yment-page/…",
    ];
    assert_eq!(e.places(), places);

    // With a mark there is less room.
    let wait = Background::start(e.stoppable(&["wait", &last]));
    let waits = || std::fs::read(e.daemon_file("waited").join(&last)).is_ok_and(|t| !t.is_empty());
    assert!(within_10s(waits), "it does not wait");
    wait.stop(KILL);
    e.until_marked(&[&*last]);
    let places = [
        "shop feature/…",
        "shop feature/…",
        "shop bugfix/…",
        "shop bugfix/…",
        "shop add…page/…",
        "shop fix…page/…",
    ];
    assert_eq!(e.places(), places);
}

#[test]
fn a_watch_reads_the_project_of_a_task_once() {
    let e = Env::new("projonce");
    e.repository("shop");
    let id = e.submit_in(&e.folder("shop"), &["sleep", "60"]);
    let mut w = Window::open(&e, 12, 100);
    w.until("the project", |now| {
        now.len() == 3 && now[2].contains(" shop ")
    });
    std::fs::remove_file(e.daemon_file("projects").join(id)).unwrap();
    w.until_drawn();
    w.until_drawn();
    assert!(w.screen.text()[2].contains(" shop "));
    assert!(e.places()[0].starts_with("- …"), "`status` reads it");
}

/// What stands in the table before the command of a job that was left.
const MARK: &str = " (nobody waits) ";
const KILL: (&str, i32) = ("-KILL", libc::SIGKILL);

/// What only the tests of the mark need.
impl Env {
    /// The ids of the tasks that `status` marks.
    fn marked(&self) -> Vec<String> {
        // So that it is no repeated check.
        let _ = std::fs::remove_file(self.home.join("status-last"));
        let o = self.qrun(&["status"]);
        assert_eq!(o.status.code(), Some(0), "{}", err(&o));
        let table = out(&o);
        let marked = table.lines().filter(|l| l.contains(MARK));
        let id = |l: &str| l.split_whitespace().next().unwrap().to_string();
        marked.map(id).collect()
    }

    fn until_marked(&self, ids: &[&str]) {
        let ok = within_10s(|| self.marked() == ids);
        assert!(ok, "{:?} and not {ids:?}", self.marked());
    }

    /// The names of the files about waits for tasks, sorted.
    fn waited(&self) -> Vec<String> {
        let files = std::fs::read_dir(self.daemon_file("waited")).unwrap();
        let mut names: Vec<_> = files
            .map(|f| f.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }
}

#[test]
fn a_job_is_marked_once_each_wait_for_it_was_stopped() {
    for stop in STOPS.into_iter().chain([KILL]) {
        let e = Env::new(&format!("mark{}", stop.0));
        // Only submitted, so it never gets the mark.
        let blocker = e.submit("test", &e.until("first"));
        let job = e.until("go");
        let (run, _) = e.noted_run(&job);
        assert_eq!(e.marked(), [""; 0], "somebody waits");
        run.stop(stop);
        assert_eq!(e.marked(), ["1"], "a queued job");

        let wait = Background::start(e.stoppable(&["wait", "1"]));
        e.until_marked(&[]);
        let (attached, _) = e.noted_run(&job);
        wait.stop(stop);
        assert_eq!(e.marked(), [""; 0], "one of two was stopped");
        attached.stop(stop);
        assert_eq!(e.marked(), ["1"], "both were stopped");

        e.make("first");
        e.assert_wait(&blocker, 0, " ok (exit 0), ");
        e.wait_for_state("1", "Running");
        assert_eq!(e.marked(), ["1"], "a running job");
        let json = out(&e.qrun(&["status", "--json"]));
        assert!(!json.contains("nobody"), "{json}");
        let wait = e.wait_beside("1");
        e.until_marked(&[]);
        e.make("go");
        assert_eq!(wait.output().status.code(), Some(0));
    }
}

#[test]
fn the_mark_is_no_change_for_a_repeated_status() {
    let e = Env::new("markrep");
    e.submit("test", "sleep 60");
    let (run, _) = e.noted_run("sleep 61");
    wait_for_states(&e, &["running", "queued"]);
    assert_status(&e, TABLE, "first call");
    run.stop(KILL);
    assert_repeat(&e, "1 running, 1 queued", "the mark has come");
    assert_eq!(e.marked(), ["1"]);
    let _wait = e.wait_beside("1");
    e.until_marked(&[]);
    assert_repeat(&e, "1 running, 1 queued", "the mark has gone");
    assert_eq!(e.qrun(&["cancel", "1"]).status.code(), Some(0));
}

/// Without the file of the task: an older qrun has queued it.
#[test]
fn a_job_of_which_nothing_is_known_gets_no_mark() {
    let e = Env::new("markold");
    let id = e.submit("test", "sleep 60");
    std::fs::remove_file(e.daemon_file("waited").join(&id)).unwrap();
    // It locks nothing that would show when it has looked. Outside a job that is before its second question.
    let looked = e.before_last_request(&["Status", "Status"], || ());
    let mut c = e.command();
    c.args(["wait", &id]).env_remove("QRUN_HOLDERS");
    let wait = Background::start(c);
    assert!(within_10s(|| *looked.lock().unwrap()), "it has not looked");
    wait.stop(KILL);
    assert_eq!(e.marked(), [""; 0]);
    assert_eq!(e.waited(), [""; 0]);
}

/// Its caller was told, so this wait was not stopped.
#[test]
fn a_wait_that_ends_with_an_error_leaves_no_mark() {
    let e = Env::new("markerr");
    let (run, _) = e.noted_run("sleep 60");
    let _version = e.greet_with("99.0.0");
    assert_eq!(run.output_within_10s().status.code(), Some(125));
    std::fs::rename(e.daemon_file("real"), e.daemon_file("socket")).unwrap();
    assert_eq!(e.marked(), [""; 0]);
}

/// As in a sandbox that lets a command read the files of the daemon only.
#[test]
fn a_wait_that_can_write_nothing_down_is_seen_all_the_same() {
    let e = Env::new("markro");
    let (run, _) = e.noted_run("sleep 60");
    run.stop(KILL);
    assert_eq!(e.marked(), ["0"]);
    let dir = e.daemon_file("waited");
    let allow = |dir_mode, file_mode| {
        let set = |path: &Path, mode| {
            std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap()
        };
        set(&dir.join("0"), file_mode);
        set(&dir, dir_mode);
    };
    allow(0o500, 0o400);
    let wait = Background::start(e.stoppable(&["wait", "0"]));
    e.until_marked(&[]);
    wait.stop(KILL);
    assert_eq!(e.marked(), ["0"]);
    allow(0o700, 0o600);
}

/// A wait inside a job has a file in `waits/` as well.
#[test]
fn a_wait_inside_a_job_counts_like_any_other() {
    let e = Env::new("markin");
    let (inner, stop, go) = (e.until("inner"), e.until("stop"), e.until("go"));
    std::fs::write(e.home.join("inner.sh"), inner).unwrap();
    let script = format!(
        "{QRUN} run -g gpu -- sh {}/inner.sh & {stop}; kill -9 $!; wait $!; {go}",
        e.home.display()
    );
    let outer = e.submit("test", &script);
    e.wait_for_state(&outer, "Running");
    let begun = || e.waited().len() == 2 && e.home.join("daemon/waits").exists();
    assert!(within_10s(begun), "{:?}", e.waited());
    assert_eq!(e.marked(), [""; 0]);
    let noted = || std::fs::read_dir(e.daemon_file("waits")).unwrap().count() == 1;
    assert!(within_10s(noted), "the inner run does not wait");
    let waits = || std::fs::read(e.daemon_file("waited").join("1")).is_ok_and(|t| !t.is_empty());
    assert!(
        within_10s(waits),
        "the inner run does not say that it waits"
    );
    e.make("stop");
    e.until_marked(&["1"]);
    e.make("inner");
    e.make("go");
    e.assert_wait("1", 0, " ok (exit 0), ");
    e.assert_wait(&outer, 0, " ok (exit 0), ");
}

#[test]
fn what_is_known_about_waits_goes_with_the_task() {
    let e = Env::new("markend");
    let old = e.submit("other", "true");
    e.wait_for_state(&old, "Done");
    let (run, _) = e.noted_run("sleep 60");
    run.stop(KILL);
    let queued = e.submit("test", "sleep 61");
    assert_eq!(e.waited(), [&*old, "1", &queued]);
    e.wait_for_state("1", "Running");
    assert_eq!(e.qrun(&["cancel", "1"]).status.code(), Some(0));
    assert_eq!(e.waited(), [&*old, &queued]);
    e.wait_for_state(&queued, "Running");

    let last = e.submit("test", "sleep 62");
    assert_eq!(e.qrun(&["cancel", &last]).status.code(), Some(0));
    assert_eq!(e.waited(), [&*old, &queued], "cancelled in the queue");

    // An older qrun leaves the file when it collects a task.
    let dir = e.daemon_file("waited");
    std::fs::write(dir.join("999"), "waited\n").unwrap();
    let o = e.qrun(&["run", "-g", "other", "--", "true"]);
    assert_eq!(o.status.code(), Some(0), "{}", err(&o));
    assert_eq!(e.waited(), [&*old, &queued], "a job has ended");

    assert_eq!(e.qrun(&["cancel", &queued]).status.code(), Some(0));
    e.age(&[(&old, WEEK + 1)]);
    e.job("true");
    assert_eq!(e.task_state(&old), None);
    assert_eq!(e.waited(), [""; 0], "pruned");
}

#[test]
fn a_watch_shows_the_mark_as_it_comes_and_goes() {
    let e = Env::new("markwat");
    let (run, _) = e.noted_run("sleep 60");
    let mut w = Window::open(&e, 12, 160);
    w.until_tasks(&["running"]);
    let marked = |now: &[&str]| now.len() == 3 && now[2].contains(MARK);
    assert!(!marked(&w.screen.text()), "{:?}", w.screen.text());
    run.stop(KILL);
    w.until("marked", marked);
    let _wait = e.wait_beside("0");
    w.until("without the mark", |now| now.len() == 3 && !marked(now));
    assert_eq!(e.qrun(&["cancel", "0"]).status.code(), Some(0));
}

#[test]
fn a_terminal_gets_the_table_every_time() {
    let e = Env::new("ttystat");
    for _ in 0..2 {
        let (code, text) = e.on_terminal(&["status"], |_| ());
        assert_eq!((code, &*text), (Some(0), EMPTY));
    }
    assert_repeat(
        &e,
        "queue empty",
        "a call from a terminal is a previous call",
    );
}

/// Gemini CLI gives its commands a terminal.
#[test]
fn a_terminal_of_gemini_cli_gets_the_one_line_for_a_repeated_status() {
    let e = Env::new("gemstat");
    let status = |value: Option<&str>| {
        let (code, text) = e.on_terminal(&["status"], |c| {
            match value {
                Some(value) => c.env("GEMINI_CLI", value),
                None => c.env_remove("GEMINI_CLI"),
            };
        });
        assert_eq!(code, Some(0));
        text
    };
    assert_eq!(status(Some("1")), EMPTY, "first call");
    let repeat = status(Some("1"));
    let start = "qrun: queue empty, no change since ";
    assert!(repeat.starts_with(start), "{repeat}");
    assert!(repeat.contains("; do not poll, "), "{repeat}");
    for other in [None, Some(""), Some("0"), Some("true")] {
        assert_eq!(status(other), EMPTY, "{other:?}");
    }
}

/// A terminal as a person sees it, as far as `status --watch` uses one. When it gets higher it shows lines
/// again that had left it at the top, as some do.
struct Screen {
    rows: usize,
    columns: usize,
    /// What has left the window at the top, oldest first.
    gone: Vec<String>,
    lines: Vec<String>,
    /// Row and column, from 0.
    cursor: (usize, usize),
    drawing: Drawing,
}

/// How far the newest drawing has come. The kernel may hand it over in several pieces.
#[derive(PartialEq)]
enum Drawing {
    Begun,
    /// Only its last newline is missing.
    Last,
    Whole,
}

impl Screen {
    fn new(rows: usize, columns: usize) -> Screen {
        Screen {
            rows,
            columns,
            gone: vec![],
            lines: vec![String::new(); rows],
            cursor: (0, 0),
            drawing: Drawing::Whole,
        }
    }

    fn put(&mut self, c: char) {
        assert!(self.cursor.1 < self.columns, "a line is too long");
        let line = &mut self.lines[self.cursor.0];
        let mut chars: Vec<char> = line.chars().collect();
        chars.resize(chars.len().max(self.cursor.1 + 1), ' ');
        chars[self.cursor.1] = c;
        *line = chars.into_iter().collect();
        self.cursor.1 += 1;
    }

    fn down(&mut self) {
        if self.drawing == Drawing::Last {
            self.drawing = Drawing::Whole;
        }
        if self.cursor.0 + 1 < self.rows {
            self.cursor.0 += 1;
        } else {
            self.gone.push(self.lines.remove(0));
            self.lines.push(String::new());
        }
    }

    /// Returns what it cannot show yet: the start of a code. Fails with a code that would have to be taken back
    /// at the end.
    fn show(&mut self, text: &str) -> String {
        let code = text.rfind('\x1b').filter(|at| text.len() < at + 3);
        let (text, later) = text.split_at(code.unwrap_or(text.len()));
        let mut rest = text.chars();
        while let Some(c) = rest.next() {
            match c {
                '\r' => self.cursor.1 = 0,
                '\n' => self.down(),
                '\x1b' => {
                    let code: String = rest.by_ref().take(2).collect();
                    let (row, column) = self.cursor;
                    match &*code {
                        "[H" => {
                            self.cursor = (0, 0);
                            self.drawing = Drawing::Begun;
                        }
                        "[K" | "[J" => {
                            let kept = self.lines[row].chars().take(column).collect();
                            self.lines[row] = kept;
                            if code == "[J" {
                                self.lines[row + 1..].fill(String::new());
                                self.drawing = Drawing::Last;
                            }
                        }
                        _ => panic!("code {code:?} in {text:?}"),
                    }
                }
                c => self.put(c),
            }
        }
        later.to_string()
    }

    fn resize(&mut self, rows: usize, columns: usize) {
        for _ in rows..self.rows {
            if self.cursor.0 + 1 < self.lines.len() {
                self.lines.pop();
            } else {
                self.gone.push(self.lines.remove(0));
                self.cursor.0 -= 1;
            }
        }
        for _ in self.rows..rows {
            match self.gone.pop() {
                Some(line) => {
                    self.lines.insert(0, line);
                    self.cursor.0 += 1;
                }
                None => self.lines.push(String::new()),
            }
        }
        (self.rows, self.columns) = (rows, columns);
    }

    /// The rows down to the last one that is not empty.
    fn text(&self) -> Vec<&str> {
        let used = self.lines.iter().rposition(|l| !l.is_empty());
        let lines = self.lines.iter().take(used.map_or(0, |last| last + 1));
        lines.map(String::as_str).collect()
    }
}

/// `qrun status --watch` in a terminal window of its own.
struct Window {
    child: Child,
    /// The side of the terminal's program. `None` once the window is closed.
    ours: Option<File>,
    /// The side of the programs in it.
    its: File,
    screen: Screen,
    /// What was read and not yet shown: a character or a code that is not whole.
    unshown: Vec<u8>,
}

impl Drop for Window {
    fn drop(&mut self) {
        // First, because nothing ends a process that waits for this terminal to be read.
        self.ours = None;
        let _ = self.child.kill();
        let ended = within_10s(|| !matches!(self.child.try_wait(), Ok(None)));
        if !std::thread::panicking() {
            assert!(ended, "process {} does not end", self.child.id());
        }
    }
}

const PROMPT: &str = "$ qrun status --watch";

impl Window {
    fn open(e: &Env, rows: usize, columns: usize) -> Window {
        use std::ptr::null_mut;
        let (mut ours, mut its) = (0, 0);
        // SAFETY: two valid places for numbers, and no name, settings or size.
        let opened =
            unsafe { libc::openpty(&mut ours, &mut its, null_mut(), null_mut(), null_mut()) };
        assert_eq!(opened, 0, "{}", std::io::Error::last_os_error());
        // SAFETY: the number is that of a file which is open. No read waits for more than is there.
        unsafe { libc::fcntl(ours, libc::F_SETFL, libc::O_NONBLOCK) };
        // SAFETY: both were just opened, and nobody else has them.
        let (ours, mut its) = unsafe { (File::from_raw_fd(ours), File::from_raw_fd(its)) };
        set_size(&ours, rows, columns);
        // What the shell has left there.
        its.write_all(format!("{PROMPT}\n").as_bytes()).unwrap();
        let mut c = e.stoppable(&["status", "--watch"]);
        c.env("TERM", "xterm");
        c.stdin(its.try_clone().unwrap());
        c.stdout(its.try_clone().unwrap());
        c.stderr(its.try_clone().unwrap());
        // SAFETY: the calls are async-signal-safe.
        unsafe {
            c.pre_exec(|| {
                // Ctrl-C and the end of the window reach only whoever has the terminal as its own.
                libc::setsid();
                match libc::ioctl(0, libc::TIOCSCTTY as _, 0) {
                    0 => Ok(()),
                    _ => Err(std::io::Error::last_os_error()),
                }
            })
        };
        Window {
            child: c.spawn().unwrap(),
            ours: Some(ours),
            its,
            screen: Screen::new(rows, columns),
            unshown: vec![],
        }
    }

    /// Show what was written since the last time.
    fn look(&mut self) {
        let new = &mut self.unshown;
        // Ends with an error when nothing is left.
        let _ = self.ours.as_ref().unwrap().read_to_end(new);
        let whole = match std::str::from_utf8(new) {
            Ok(_) => new.len(),
            Err(e) => e.valid_up_to(),
        };
        let part = new.split_off(whole);
        let later = self.screen.show(std::str::from_utf8(new).unwrap());
        *new = [later.into_bytes(), part].concat();
    }

    /// Wait until the window shows this, and not a table that is only half drawn.
    fn until(&mut self, what: &str, shown: impl Fn(&[&str]) -> bool) {
        let ok = within_10s(|| {
            self.look();
            self.screen.drawing == Drawing::Whole && shown(&self.screen.text())
        });
        assert!(ok, "not {what}: {:#?}", self.screen.text());
    }

    /// Wait until the table has been drawn again.
    fn until_drawn(&mut self) {
        let time = self.screen.lines[0].clone();
        self.until("drawn again", |now| now.first().is_some_and(|l| *l != time));
    }

    fn until_tasks(&mut self, states: &[&str]) {
        self.until(&format!("{states:?}"), |now| {
            let rows = now.iter().skip(2);
            let now: Vec<_> = rows.filter_map(|l| l.split_whitespace().nth(2)).collect();
            now == states
        });
    }

    fn type_keys(&mut self, keys: &str) {
        let mut ours = self.ours.as_ref().unwrap();
        ours.write_all(keys.as_bytes()).unwrap();
    }

    fn signal(&self, name: &str) {
        signal(&self.child.id().to_string(), name);
    }

    /// How it has ended. The terminal is read meanwhile: on macOS a process that has one as its own ends only
    /// when all that was written there has been read, also after KILL.
    fn ended(&mut self) -> std::process::ExitStatus {
        let mut status = None;
        let ended = within_10s(|| {
            if self.ours.is_some() {
                self.look();
            }
            status = self.child.try_wait().unwrap();
            status.is_some()
        });
        assert!(ended, "still running");
        status.unwrap()
    }

    fn resize(&mut self, rows: usize, columns: usize) {
        self.look();
        set_size(self.ours.as_ref().unwrap(), rows, columns);
        self.screen.resize(rows, columns);
    }

    /// The settings of the terminal, as text.
    fn settings(&self) -> String {
        // Of the side that stays: macOS closes the other for everybody once the first program there has ended.
        let ours = self.ours.as_ref().unwrap().as_raw_fd();
        // SAFETY: zeros are valid there, and the pointer is to one.
        let s = unsafe {
            let mut s: libc::termios = std::mem::zeroed();
            assert_eq!(libc::tcgetattr(ours, &mut s), 0);
            s
        };
        let flags = [s.c_iflag, s.c_oflag, s.c_cflag, s.c_lflag];
        format!("{flags:?} {:?}", s.c_cc)
    }
}

fn set_size(terminal: &File, rows: usize, columns: usize) {
    let size = libc::winsize {
        ws_row: rows as u16,
        ws_col: columns as u16,
        ws_xpixel: 0,
        ws_ypixel: 0,
    };
    // SAFETY: the pointer is to a valid size.
    let set = unsafe { libc::ioctl(terminal.as_raw_fd(), libc::TIOCSWINSZ, &size) };
    assert_eq!(set, 0, "{}", std::io::Error::last_os_error());
}

/// A table without its times.
fn without_times<'a>(lines: impl IntoIterator<Item = &'a str>) -> Vec<String> {
    let words = lines.into_iter().map(|l| {
        let words = l.split_whitespace().enumerate();
        let words = words.filter(|(i, _)| ![3, 4].contains(i));
        words.map(|(_, w)| w).collect::<Vec<_>>().join(" ")
    });
    words.collect()
}

#[test]
fn a_watch_draws_the_table_of_status_again_in_place() {
    let e = Env::new("watch");
    e.submit("test", "sleep 60");
    let mut w = Window::open(&e, 12, 160);
    w.until_tasks(&["running"]);
    let second = e.submit("test", "printf '\u{1b}[2J\u{7}'; sleep 61");
    w.until_tasks(&["running", "queued"]);
    let time = w.screen.lines[0].clone();
    let read = chrono::NaiveDateTime::parse_from_str(&time, "%Y-%m-%d %H:%M:%S");
    assert!(read.is_ok(), "{time}");
    let (_, table) = e.on_terminal(&["status"], |_| ());
    let shown = w.screen.text();
    assert_eq!(
        without_times(shown[1..].iter().copied()),
        without_times(table.lines())
    );
    assert_eq!(e.qrun(&["cancel", &second]).status.code(), Some(0));
    w.until_tasks(&["running"]);

    // Keys do nothing, and what the terminal shows of them does not stay.
    w.type_keys("q\n\n\nk");
    w.until_drawn();
    w.until_drawn();
    assert_eq!(w.screen.text().len(), 3, "{:?}", w.screen.text());
    // No old table is left, and what the shell had written is.
    assert_eq!(w.screen.gone, [PROMPT]);
}

/// Nothing has to be put back, so any signal will do. `Screen` knows no code that changes the terminal.
#[test]
fn a_watch_leaves_the_last_table_and_the_terminal_as_it_was() {
    let e = Env::new("watchend");
    e.submit("test", "sleep 60");
    for (name, number) in STOPS.into_iter().chain([("Ctrl-C", libc::SIGINT)]) {
        let mut w = Window::open(&e, 12, 100);
        let settings = w.settings();
        w.until_tasks(&["running"]);
        match name {
            "Ctrl-C" => w.type_keys("\u{3}"),
            name => w.signal(name),
        }
        assert_eq!(w.ended().signal(), Some(number), "{name}");
        w.look();
        assert_eq!(w.screen.cursor.0, 3, "{name}");
        // The terminal itself shows the key.
        let text = w.screen.text().join("\n").replace("\n^C", "");
        assert_eq!(text.lines().count(), 3, "{name}: {text}");
        assert!(text.ends_with("sh -c 'sleep 60'"), "{name}: {text}");
        assert_eq!(w.settings(), settings, "{name}");
    }

    let mut w = Window::open(&e, 12, 100);
    w.until_tasks(&["running"]);
    w.ours = None;
    assert!(!w.ended().success(), "the window is closed");
}

#[test]
fn a_watch_that_goes_on_after_a_stop_keeps_what_the_shell_has_written() {
    let e = Env::new("watchfg");
    e.submit("test", "sleep 60");
    let mut w = Window::open(&e, 12, 100);
    w.until_tasks(&["running"]);
    w.signal("-STOP");
    let pid = w.child.id().to_string();
    assert!(within_10s(
        || process(&pid).is_some_and(|p| p.starts_with('T'))
    ));
    w.look();
    let shell = ["Stopped", "$ echo hi", "hi", "$ fg"];
    w.its
        .write_all((shell.join("\n") + "\n").as_bytes())
        .unwrap();
    w.signal("-CONT");
    w.until("a table of its own", |now| {
        now.len() == 3 && !now.contains(&"hi")
    });
    w.until_drawn();
    assert_eq!(w.screen.text().len(), 3, "{:?}", w.screen.text());
    // The prompt, the last table before the stop, and what the shell has written.
    assert_eq!(w.screen.gone.len(), 8, "{:?}", w.screen.gone);
    assert_eq!(w.screen.gone[4..], shell);
}

#[test]
fn a_watch_fits_the_window_also_when_that_changes() {
    let e = Env::new("watchfit");
    for n in 60..66 {
        e.submit("test", &format!("sleep {n}"));
    }
    let mut w = Window::open(&e, 5, 40);
    // `Screen` fails if a line is longer than the window.
    let is_cut = |now: &[&str]| now.len() == 4 && now[2].ends_with('…') && now[3] == "… 5 more";
    w.until("cut", is_cut);
    w.until_drawn();
    assert_eq!(w.screen.gone, [PROMPT]);
    // The terminal shows the old line again, which must not be drawn over.
    w.resize(20, 100);
    w.until("whole", |now| {
        now.len() == 8 && now[1].starts_with(TABLE) && now[7].ends_with("sh -c 'sleep 65'")
    });
    assert_eq!(w.screen.gone[0], PROMPT);
    w.resize(4, 30);
    w.until("cut again", |now| now.len() == 3 && now[2] == "… 6 more");
}

#[test]
fn a_watch_is_no_previous_call_of_status() {
    let e = Env::new("watchlast");
    e.submit("test", "sleep 60");
    let mut w = Window::open(&e, 12, 100);
    w.until_tasks(&["running"]);
    w.until_drawn();
    assert!(!e.home.join("status-last").exists());
    assert_status(&e, TABLE, "the first call beside a watch");
    assert_repeat(&e, "1 running", "the second one");
    e.submit("test", "sleep 61");
    w.until_tasks(&["running", "queued"]);
    assert_status(&e, TABLE, "a change that the watch has shown");
}

const NO_DAEMON: &str = "qrun: queue empty (no daemon)";

#[test]
fn a_watch_neither_starts_a_daemon_nor_keeps_one_alive() {
    let e = Env::new("watchnod");
    let mut w = Window::open(&e, 12, 100);
    let none = |now: &[&str]| now.len() == 2 && now[1] == NO_DAEMON;
    w.until("no daemon", none);
    w.until_drawn();
    let files: Vec<_> = std::fs::read_dir(&e.home).unwrap().collect();
    assert_eq!(files.len(), 1, "it has written something: {files:?}");

    e.submit("test", "sleep 60");
    w.until_tasks(&["running"]);
    e.stop_daemon();
    w.until("the daemon has stopped", none);
    e.idle_limit(500);
    let id = e.submit("test", "sleep 61");
    w.until("the next daemon", |now| {
        now.last().unwrap().ends_with("sh -c 'sleep 61'")
    });
    assert_eq!(e.qrun(&["cancel", &id]).status.code(), Some(0));
    w.until("an idle daemon has ended", none);
    assert!(within_10s(|| e.daemon_ended()));
}

/// The daemon and its job go on, but its directory was deleted or moved, or only the files in it are gone.
#[test]
fn a_watch_does_not_call_the_queue_of_a_lost_daemon_empty() {
    std::thread::scope(|s| {
        for way in ["moved", "deleted", "emptied"] {
            s.spawn(move || {
                let e = Env::new("watchlost");
                e.submit("test", "sleep 60");
                let pid = e.daemon_pid().expect("a running daemon");
                let lost = Unreachable(pid.clone());
                let mut before = Window::open(&e, 12, 80);
                before.until_tasks(&["running"]);
                let dir = e.home.join("daemon");
                match way {
                    "moved" => std::fs::rename(&dir, e.home.join("away")).unwrap(),
                    "deleted" => std::fs::remove_dir_all(&dir).unwrap(),
                    _ => {
                        let mut rm = Command::new("sh");
                        rm.args(["-c", r#"rm -rf "${0:?}"/*"#]).arg(&dir);
                        assert!(rm.status().unwrap().success());
                    }
                }
                let files = || {
                    let all = std::fs::read_dir(&e.home).unwrap().flatten();
                    let mut names: Vec<_> = all.map(|f| f.file_name()).collect();
                    names.sort();
                    let inside = std::fs::read_dir(&dir).map(Iterator::count).ok();
                    (names, inside)
                };
                let there = files();
                // Nobody can wait for this lock while the watch looks.
                let lock = File::open(e.home.join("lock")).unwrap();
                lock.lock().unwrap();
                let mut after = Window::open(&e, 12, 80);
                let line = format!(
                    "qrun: the daemon runs (process {pid}), but cannot be reached; see qrun status"
                );
                for w in [&mut before, &mut after] {
                    let says_so = |now: &[&str]| {
                        assert_ne!(now.get(1), Some(&NO_DAEMON), "{way}");
                        now.len() == 2 && now[1] == line
                    };
                    w.until("the lost daemon", says_so);
                    w.until_drawn();
                    w.until("the lost daemon again", says_so);
                }
                assert_eq!(files(), there, "{way}: it has written something");
                assert!(process(&pid).is_some(), "{way}: it was stopped");

                drop(lost);
                let none = |now: &[&str]| now.len() == 2 && now[1] == NO_DAEMON;
                before.until("the daemon has ended", none);
                after.until("the daemon has ended", none);
                lock.unlock().unwrap();
                assert_eq!(e.qrun(&["status"]).status.code(), Some(0));
                before.until("the next daemon", |now| {
                    now.last() == Some(&"qrun: queue empty")
                });
            });
        }
    });
}

#[test]
fn a_watch_goes_on_when_the_daemon_does_not_answer_for_a_while() {
    let e = Env::new("watchsil");
    e.submit("test", "sleep 60");
    let mut w = Window::open(&e, 12, 100);
    w.until_tasks(&["running"]);
    let (socket, real) = (e.daemon_file("socket"), e.daemon_file("real"));
    std::fs::rename(&socket, &real).unwrap();
    let listener = UnixListener::bind(&socket).unwrap();
    // Its clients are gone at once.
    std::thread::spawn(move || listener.incoming().for_each(drop));
    w.until("silence", |now| {
        now.len() == 2 && now[1].starts_with("qrun: the daemon does not answer: ")
    });
    std::fs::rename(&real, &socket).unwrap();
    w.until_tasks(&["running"]);
}

#[test]
fn an_error_ends_a_watch_below_its_last_table() {
    let e = Env::new("watcherr");
    e.submit("test", "sleep 60");
    let mut w = Window::open(&e, 12, 200);
    w.until_tasks(&["running"]);
    e.greet_with("0.1.0");
    assert_eq!(w.ended().code(), Some(125));
    w.look();
    let text = w.screen.text();
    assert_eq!(text.len(), 4, "{text:?}");
    assert!(text[2].ends_with("sh -c 'sleep 60'"), "{text:?}");
    assert!(
        text[3].starts_with("qrun: a daemon of another qrun version "),
        "{text:?}"
    );
    std::fs::rename(e.daemon_file("real"), e.daemon_file("socket")).unwrap();
}

#[test]
fn a_watch_is_for_a_person_only() {
    let e = Env::new("watchwho");
    let line = "qrun: --watch is for a person at a terminal; to wait for a task: qrun wait ID\n";
    for args in [&["status", "--watch"][..], &["status", "--watch", "--json"]] {
        let o = e.qrun(args);
        assert_eq!(
            (o.status.code(), &*out(&o), &*err(&o)),
            (Some(125), "", line)
        );
    }
    let cases: [(&[&str], &str, &str); 3] = [
        (&["status", "--watch"], "GEMINI_CLI", "1"),
        (&["status", "--watch"], "TERM", "dumb"),
        (&["status", "--watch", "--json"], "TERM", "xterm"),
    ];
    for (args, name, value) in cases {
        let notes = e.home.join("notes");
        let (code, text) = e.on_terminal(args, |c| {
            c.env("TERM", "xterm").env(name, value);
            c.stderr(File::create(&notes).unwrap());
        });
        assert_eq!((code, &*text), (Some(125), ""), "{name}={value}");
        assert_eq!(std::fs::read_to_string(&notes).unwrap(), line);
    }
    assert!(!e.home.join("daemon").exists());

    let help = out(&e.qrun(&["status", "--help"]));
    assert!(help.contains("For a person at a terminal: "), "{help}");
    // The README shows the same text (`tests/docs.rs`).
    let instructions = out(&e.qrun(&["instructions"]));
    assert!(!instructions.contains("--watch"));
}

/// Holds what `waits_as_a_child` is to do.
const CHILD: &str = "QRUN_TEST_WAIT";

/// No test of its own. The tests below run this program again with only this one, which then is a `run` or a
/// `wait` that says at each look, and not every 4 minutes, that it still waits.
///
/// Its daemon has to run: if it has ended, qrun starts this program as the daemon, and that runs every test with
/// `daemon` in its name. So the child may start no process, and ends with an error instead. The limit does not
/// hold for root.
#[test]
fn waits_as_a_child() {
    let Ok(what) = std::env::var(CHILD) else {
        return;
    };
    let none = libc::rlimit {
        rlim_cur: 0,
        rlim_max: 0,
    };
    // SAFETY: the limits are valid for the call.
    assert_eq!(unsafe { libc::setrlimit(libc::RLIMIT_NPROC, &none) }, 0);
    let silence = qrun::cmd::silence();
    assert!(silence.is_none_or(|s| s == Duration::from_secs(240)));
    let silence = silence.map(|_| Duration::ZERO);
    let code = match what.split_once(' ').unwrap() {
        ("wait", id) => qrun::cmd::wait(id.parse().unwrap(), None, silence),
        (_, script) => {
            let cmd = ["sh", "-c", script].map(String::from);
            qrun::cmd::run("test", None, None, &cmd, silence)
        }
    };
    std::process::exit(code.unwrap());
}

/// What only the tests of the sign of life need.
impl Env {
    /// `what` is `wait ID` or `run SCRIPT`.
    fn child(&self, what: &str, gemini: Option<&str>) -> Command {
        let mut c = Command::new(std::env::current_exe().unwrap());
        c.args(["--exact", "--nocapture", "waits_as_a_child"])
            .env("QRUN_HOME", &self.home)
            .env("QRUN_CONFIG", self.home.join("config.toml"))
            .env("NO_COLOR", "1")
            .env(CHILD, what)
            .env_remove("GEMINI_CLI");
        if let Some(value) = gemini {
            c.env("GEMINI_CLI", value);
        }
        c
    }
}

/// What qrun has printed in a child, after what the test harness says.
fn child_report(o: &Output) -> String {
    let text = out(o);
    text[text.find("qrun: ").expect("a report")..].to_string()
}

#[test]
fn under_gemini_cli_a_wait_says_where_its_job_stands() {
    let e = Env::new("gemwait");
    for command in ["run", "wait"] {
        let [first, second] = ["first", "second"].map(|name| format!("{command}-{name}"));
        let before = e.submit("test", &e.until(&first));
        e.wait_for_state(&before, "Running");
        let script = format!("{}; exit 3", e.until(&second));
        let what = match command {
            "run" => format!("run {script}"),
            _ => format!("wait {}", e.submit("test", &script)),
        };
        let id = before.parse::<u64>().unwrap() + 1;
        let said = e.home.join(command);
        let mut c = e.child(&what, Some("1"));
        own_files_only(&mut c);
        c.stdout(Stdio::piped())
            .stderr(File::create(&said).unwrap());
        let child = Background(Some(c.spawn().unwrap()), what);
        let said = || std::fs::read_to_string(&said).unwrap();

        let queued = format!("qrun: task {id} still queued, 1 ahead\n");
        assert!(within_10s(|| said().contains(&queued)), "{}", said());
        e.make(&first);
        let running = format!("qrun: task {id} still running, ");
        assert!(within_10s(|| said().contains(&running)), "{}", said());
        e.make(&second);
        let o = child.output();
        assert_eq!(o.status.code(), Some(3), "{}", said());
        let report = child_report(&o);
        let start = format!("qrun: no output\nqrun: task {id} failed (exit 3), ");
        assert!(report.starts_with(&start), "{report}");
        assert_eq!(report.lines().count(), 2, "{report}");
        let note = format!("qrun: queued task {id} in group test, 1 ahead");
        for line in said().lines() {
            let known = line == note || line == queued.trim_end() || line.starts_with(&running);
            // Between the two jobs nothing is ahead.
            let next = line == format!("qrun: task {id} still queued");
            assert!(known || next, "{line}");
        }
    }
}

#[test]
fn without_gemini_cli_a_wait_is_silent() {
    let e = Env::new("nogem");
    for (n, other) in [None, Some(""), Some("0"), Some("true")].iter().enumerate() {
        let go = format!("go{n}");
        let id = e.submit("test", &e.until(&go));
        let wait = Background::start(e.child(&format!("wait {id}"), *other));
        // It has looked by then. If not, this shows less, and does not fail.
        std::thread::sleep(Duration::from_millis(500));
        e.make(&go);
        let o = wait.output();
        assert_eq!(
            (o.status.code(), err(&o)),
            (Some(0), "".into()),
            "{other:?}"
        );
    }
}

/// The end of a pipe that takes no byte more, and the other end.
fn full_pipe() -> (std::io::PipeReader, std::io::PipeWriter) {
    let (reader, mut writer) = std::io::pipe().unwrap();
    let blocks = |flag: libc::c_int| {
        // SAFETY: the number is that of a file which is open.
        let set = unsafe { libc::fcntl(writer.as_raw_fd(), libc::F_SETFL, flag) };
        assert_eq!(set, 0);
    };
    blocks(libc::O_NONBLOCK);
    for size in [4096, 1] {
        let bytes = vec![b'x'; size];
        while (&writer).write(&bytes).is_ok() {}
    }
    blocks(0);
    writer.flush().unwrap();
    (reader, writer)
}

/// Neither may it end the wait, nor hold it up.
#[test]
fn a_sign_of_life_that_cannot_be_written_changes_no_wait() {
    let e = Env::new("gemfull");
    let (_reader, writer) = full_pipe();
    let mut writer = Some(writer);
    for stderr in ["gone", "full pipe", "full disk"] {
        let id = e.submit(
            "test",
            &format!("{}; exit 3", e.until(&stderr.replace(' ', "-"))),
        );
        let mut c = e.child(&format!("wait {id}"), Some("1"));
        own_files_only(&mut c);
        c.stdout(Stdio::piped());
        match stderr {
            "gone" => close_stderr(&mut c),
            "full pipe" => {
                c.stderr(writer.take().unwrap());
            }
            _ => {
                let file = e.full_file(&mut c);
                c.stderr(file);
            }
        }
        let wait = Background(Some(c.spawn().unwrap()), stderr.into());
        // It has tried by then. If not, this shows less, and does not fail.
        std::thread::sleep(Duration::from_millis(500));
        e.make(&stderr.replace(' ', "-"));
        let o = wait.output();
        assert_eq!(o.status.code(), Some(3), "{stderr}");
        let start = format!("qrun: no output\nqrun: task {id} failed (exit 3), ");
        assert!(
            child_report(&o).starts_with(&start),
            "{stderr}: {}",
            out(&o)
        );
    }
}

/// What only the tests without a daemon need.
impl Env {
    /// Stop the daemon, and let no command start another one.
    fn block_daemon(&self) {
        self.stop_daemon();
        let daemon = self.home.join("daemon");
        std::fs::rename(&daemon, self.home.join("away")).unwrap();
        std::fs::write(&daemon, "in the way").unwrap();
    }
}

#[test]
fn a_status_without_a_daemon_says_nothing_about_the_queue() {
    let e = Env::new("nodaemon");
    assert_status(&e, EMPTY, "first call");
    let last = || std::fs::read_to_string(e.home.join("status-last")).unwrap();
    let before = last();
    e.block_daemon();
    for args in [&["status"][..], &["status", "--json"]] {
        assert_one_error_line(&e.qrun(args), 125);
    }
    assert_eq!(last(), before);
}

#[test]
fn a_saved_result_needs_no_daemon() {
    let e = Env::new("saved");
    let id = e.submit("test", "echo kept; exit 3");
    let first = out(&e.qrun(&["wait", &id]));
    e.block_daemon();
    let o = e.qrun(&["wait", &id]);
    assert_eq!((o.status.code(), err(&o)), (Some(3), String::new()));
    let text = out(&o);
    let (line, report) = text.split_once('\n').unwrap();
    let start = format!("qrun: saved result of task {id}, created ");
    assert!(line.starts_with(&start), "{line}");
    assert_eq!(report, first);
    let o = e.qrun(&["log", "--print", &id]);
    assert_eq!(out(&o), format!("{line}\nkept\n"));
    let o = e.qrun(&["log", &id]);
    assert_eq!((o.status.code(), err(&o)), (Some(0), format!("{line}\n")));
    assert_one_error_line(&e.qrun(&["wait", "99"]), 125);
}

/// The pipe is one that Rust has made for another test and not marked close-on-exec yet.
#[test]
fn a_command_of_a_test_keeps_no_pipe_of_another_test_open() {
    let e = Env::new("fds");
    let mut fds = [0; 2];
    // SAFETY: the pointer is valid, and nothing else owns the two new files.
    let (mut from, to) = unsafe {
        assert_eq!(libc::pipe(fds.as_mut_ptr()), 0);
        (File::from_raw_fd(fds[0]), File::from_raw_fd(fds[1]))
    };
    let read = e.home.join("read");
    let mut c = e.command();
    c.args(["run", "-g", "test", "--", "sh", "-c"])
        .args(["sleep 2; [ -e \"$0\" ]", read.to_str().unwrap()]);
    let long = c
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    drop(to);
    from.read_to_end(&mut Vec::new()).unwrap();
    File::create(read).unwrap();
    let code = ended_in_time(long, &named(&c)).status.code();
    assert_eq!(code, Some(0), "the pipe was open until the command ended");
}

/// A caller waits for the end of its pipe, so a daemon that held the pipe open would hang it. Checks
/// stdout and stderr, and a third file such as a shell or make passes on.
#[test]
fn the_daemon_keeps_no_file_of_the_caller_open() {
    let e = Env::new("pipe");
    for redirect in ["", "3>&1 >/dev/null 2>&1"] {
        let mut c = e.command();
        let qrun = c.get_program().to_os_string();
        let envs: Vec<_> = c
            .get_envs()
            .filter_map(|(k, v)| Some((k.to_os_string(), v?.to_os_string())))
            .collect();
        c = Command::new("sh");
        c.args(["-c", &format!("\"$0\" status {redirect}")])
            .arg(qrun)
            .envs(envs);
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || tx.send(c.output().unwrap()));
        let o = rx.recv_timeout(Duration::from_secs(15));
        let o = o.unwrap_or_else(|_| panic!("the pipe stays open with {redirect:?}"));
        assert_eq!(o.status.code(), Some(0), "{}", err(&o));
        e.stop_daemon();
    }
}

#[test]
fn ten_runs_at_once_start_one_daemon_and_never_overlap() {
    let e = Env::new("ten");
    let busy = e.home.join("busy");
    let runs: Vec<_> = (0..10)
        .map(|i| {
            // `mkdir` fails if another job is between its `mkdir` and its `rmdir`.
            let job = format!("mkdir \"$0\" && sleep 0.1 && rmdir \"$0\" && echo job {i}");
            let mut c = e.command();
            c.args(["run", "-g", e.group, "--", "sh", "-c", &job])
                .arg(&busy);
            Background::start(c)
        })
        .collect();
    let outputs: Vec<Output> = runs.into_iter().map(Background::output).collect();
    for (i, o) in outputs.iter().enumerate() {
        assert_eq!(o.status.code(), Some(0), "{}{}", out(o), err(o));
        assert!(out(o).contains(&format!("job {i}\n")), "{}", out(o));
    }
    let id = |o: &Output| err(o).split(' ').nth(3).unwrap().to_string();
    let ids: std::collections::BTreeSet<_> = outputs.iter().map(id).collect();
    assert_eq!(ids.len(), 10, "{ids:?}");
    let log = std::fs::read_to_string(e.daemon_file("daemon.log")).unwrap();
    assert_eq!(log.matches("Using unix socket").count(), 1, "{log}");
    assert!(!log.contains("qrun: "), "a second daemon gave up: {log}");
    assert!(e.daemon_pid().is_some());
}

#[test]
fn the_queue_goes_on_after_the_daemon_was_stopped() {
    let e = Env::new("term");
    let running = e.submit("test", "sleep 60");
    let queued = e.submit("test", "echo second");
    let other_running = e.submit("other", "sleep 61");
    let other_queued = e.submit("other", "echo fourth");
    let tasks = |e: &Env| out(&e.qrun(&["status"])).matches(" running ").count();
    assert!(within_10s(|| tasks(&e) == 2), "two jobs run");
    e.stop_daemon();

    let o = e.qrun(&["status"]);
    assert_eq!(o.status.code(), Some(0), "{}", err(&o));
    for (_, group) in e.state()["groups"].as_object().unwrap() {
        assert_eq!(group["status"], "Running", "{}", e.state()["groups"]);
    }
    for (id, line) in [(queued, "second\n"), (other_queued, "fourth\n")] {
        let o = e.qrun(&["wait", &id]);
        assert_eq!(o.status.code(), Some(0), "{}{}", out(&o), err(&o));
        assert!(out(&o).contains(line), "{}", out(&o));
    }
    for id in [running, other_running] {
        let o = e.qrun(&["wait", &id]);
        assert_eq!(o.status.code(), Some(137), "{}{}", out(&o), err(&o));
    }
}

/// The two `run` are blocked when the daemon stops: they start it again and go on waiting. So does a `wait`, also with
/// nobody beside it who could do it.
#[test]
fn a_blocked_run_survives_a_stopped_daemon() {
    let e = Env::new("blocked");
    let start = |script: &str| {
        let mut c = e.command();
        c.args(["run", "-g", e.group, "--", "sh", "-c", script]);
        Background::start(c)
    };
    let status = || out(&e.qrun(&["status"]));
    let running = start("sleep 60");
    assert!(within_10s(|| status().contains(" running ")));
    let queued = start("echo second");
    assert!(within_10s(|| status().contains(" queued ")));
    e.stop_daemon();
    let o = running.output();
    assert_eq!(o.status.code(), Some(137), "{}{}", out(&o), err(&o));
    let o = queued.output();
    assert_eq!(o.status.code(), Some(0), "{}{}", out(&o), err(&o));
    assert!(out(&o).contains("second\n"), "{}", out(&o));

    let first = e.submit("test", "sleep 60");
    let third = e.submit("test", "echo third; exit 3");
    let mut wait = e.wait_beside(&third);
    // It has asked the daemon by then. If not, this shows less, and does not fail.
    std::thread::sleep(Duration::from_millis(500));
    assert!(matches!(wait.0.as_mut().unwrap().try_wait(), Ok(None)));
    e.stop_daemon();
    let o = wait.output();
    assert_eq!(o.status.code(), Some(3), "{}{}", out(&o), err(&o));
    assert!(out(&o).contains("third\n"), "{}", out(&o));
    e.assert_wait(&first, 137, KILLED);
}

/// A daemon that was told to stop answers for a moment longer. Commands that come in that moment
/// must not fail when it goes away under them. They keep coming until it has ended: one that still
/// answered the next `status` could be gone, with its `pueue.pid`, right after that.
#[test]
fn commands_do_not_fail_while_the_daemon_stops() {
    let e = Env::new("stop");
    let mut batch = 0;
    for round in 0..5 {
        assert_eq!(e.qrun(&["status"]).status.code(), Some(0));
        let pid = e.daemon_pid().unwrap();
        signal(&pid, "-TERM");
        let ended = within_10s(|| {
            batch += 1;
            let submits: Vec<_> = (0..6)
                .map(|i| {
                    let mut c = e.command();
                    c.args(["submit", "-g", &format!("g{i}"), "--", "true"])
                        .arg(batch.to_string());
                    Background::start(c)
                })
                .collect();
            for s in submits {
                let o = s.output();
                assert_eq!(o.status.code(), Some(0), "round {round}: {}", err(&o));
            }
            process(&pid).is_none()
        });
        assert!(ended, "round {round}: still running");
    }
}

/// A job gets the directory and environment of its own caller, not those of the command that started
/// the daemon. The daemon does not have them either.
#[test]
fn a_job_sees_nothing_of_the_command_that_started_the_daemon() {
    let e = Env::new("caller");
    let o = e
        .command()
        .arg("status")
        .env("QRUN_TEST_STARTER", "1")
        .current_dir("/usr")
        .output()
        .unwrap();
    assert_eq!(o.status.code(), Some(0), "{}", err(&o));
    // The command line and the variables. They are not printed when this fails.
    let pid = e.daemon_pid().expect("a running daemon");
    let ps = Command::new("ps")
        .args(["eww", "-o", "command=", "-p", &pid])
        .output();
    let daemon = out(&ps.unwrap());
    assert!(daemon.contains("NO_COLOR=1"), "ps does not show them");
    assert!(!daemon.contains("QRUN_TEST_STARTER"), "the daemon has it");
    let script = "echo \"[$QRUN_TEST_STARTER] $(pwd -P)\"";
    let o = e
        .command()
        .args(["run", "--", "sh", "-c", script])
        .current_dir("/usr/bin")
        .output_in_time();
    assert!(out(&o).contains("[] /usr/bin\n"), "{}", out(&o));
}

/// The user's own pueue has a config and an alias for `echo`. Neither may be used, and nothing may
/// be written to the home directory. This is about the command: the daemon has the `HOME` of the user
/// database, and `every_path_of_the_daemon_is_in_its_directory` shows that it looks for no aliases there.
#[test]
fn qrun_home_holds_everything() {
    let e = Env::new("home");
    let user = e.home.join("user");
    for dir in ["Library/Application Support/pueue", ".config/pueue"] {
        let dir = user.join(dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("pueue_aliases.yml"), "echo: 'echo ALIASED'\n").unwrap();
        std::fs::write(dir.join("pueue.yml"), "not a config\n").unwrap();
    }
    let files = || {
        let o = Command::new("find").arg(&user).output().unwrap();
        out(&o)
    };
    let before = files();
    let o = e
        .command()
        .args(["run", "--", "echo", "hello"])
        .env("HOME", &user)
        .env_remove("XDG_CONFIG_HOME")
        .output_in_time();
    assert_eq!(o.status.code(), Some(0), "{}{}", out(&o), err(&o));
    assert!(out(&o).contains("qrun: 1 line\nhello\n"), "{}", out(&o));
    assert_eq!(files(), before);
    let mut names: Vec<String> = std::fs::read_dir(&e.home)
        .unwrap()
        .map(|f| f.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    assert_eq!(names, ["config.toml", "daemon", "lock", "logs", "user"]);
}

/// As root under a `sudo` that keeps `HOME`, only the other way round. The empty name of a group is refused before
/// anything of the queue is touched, which without `QRUN_HOME` is that of whoever runs the tests.
#[test]
fn a_command_with_the_home_of_another_user_says_that_jobs_can_overlap() {
    // SAFETY: geteuid has no preconditions.
    if unsafe { libc::geteuid() } == 0 {
        eprintln!("not tested: this is root, and the home of another user is not known");
        return;
    }
    let root = if cfg!(target_os = "macos") {
        "/var/root"
    } else {
        "/root"
    };
    let e = Env::new("otherhome");
    let run = |c: &mut Command| {
        let o = c.args(["run", "-g", "", "--", "true"]).env("HOME", root);
        let o = o.output_in_time();
        assert_eq!(o.status.code(), Some(125), "{}", err(&o));
        err(&o)
    };
    let refused = "qrun: -g needs the name of a group\n";
    let text = run(e.command().env_remove("QRUN_HOME"));
    let start =
        format!("qrun: HOME is {root}, the home of another user, but this is the queue in /");
    assert!(text.starts_with(&start), "{text}");
    let end = format!(": jobs of the two can overlap\n{refused}");
    assert!(text.ends_with(&end), "{text}");
    assert_eq!(text.lines().count(), 2, "{text}");
    // This names the queue.
    assert_eq!(run(&mut e.command()), refused);
}

const INSTRUCTIONS: &str = include_str!("../src/instructions.md");

#[test]
fn instructions_need_no_queue_and_no_config() {
    let e = Env::new("instr");
    std::fs::write(e.home.join("config.toml"), "[groups\n").unwrap();
    let folder = |mode| std::fs::set_permissions(&e.home, PermissionsExt::from_mode(mode)).unwrap();
    folder(0o500);
    let o = e.qrun(&["instructions"]);
    folder(0o700);
    assert_eq!((o.status.code(), err(&o)), (Some(0), "".into()));
    assert_eq!(out(&o), INSTRUCTIONS);
    // Root can write there all the same.
    let files = std::fs::read_dir(&e.home).unwrap();
    let names: Vec<_> = files.map(|f| f.unwrap().file_name()).collect();
    assert_eq!(names, ["config.toml"], "nothing was started or written");
}

#[test]
fn instructions_leave_out_the_line_about_another_home() {
    let root = if cfg!(target_os = "macos") {
        "/var/root"
    } else {
        "/root"
    };
    let e = Env::new("instrhome");
    let mut c = e.command();
    c.arg("instructions").env_remove("QRUN_HOME");
    let o = c.env("HOME", root).output_in_time();
    assert_eq!((o.status.code(), err(&o)), (Some(0), "".into()));
    assert_eq!(out(&o), INSTRUCTIONS);
}

fn mode(path: &Path) -> u32 {
    std::fs::metadata(path).unwrap().permissions().mode() & 0o777
}

#[test]
fn a_new_daemon_directory_is_private_and_an_existing_one_is_not_changed() {
    let e = Env::new("mode");
    let dir = e.home.join("daemon");
    assert_eq!(e.qrun(&["status"]).status.code(), Some(0));
    assert_eq!(mode(&dir), 0o700);
    e.stop_daemon();
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o750)).unwrap();
    assert_eq!(e.qrun(&["status"]).status.code(), Some(0));
    assert_eq!(mode(&dir), 0o750);
}

/// Whoever may enter `QRUN_HOME` could otherwise lock the file in it, and no command would go on.
#[test]
fn a_new_qrun_home_and_the_lock_are_for_this_user_only() {
    let outer = Env::new("homemode");
    let e = Env {
        group: "heavy",
        home: outer.home.join("new"),
    };
    let caller = ["sh", "-c", "umask 000; exec \"$@\"", "sh"];
    let o = e.qrun_under(&caller, &["run", "--", "true"]);
    assert_eq!(o.status.code(), Some(0), "{}", err(&o));
    assert_eq!(mode(&e.home), 0o700);
    assert_eq!(mode(&e.home.join("lock")), 0o600);
}

/// As with an older qrun beside this one: both have to lock the same file.
#[test]
fn a_lock_that_is_held_gets_its_mode_and_stays_held() {
    let e = Env::new("oldlock");
    assert_eq!(e.qrun(&["status"]).status.code(), Some(0));
    let lock = e.home.join("lock");
    let older = OpenOptions::new().append(true).open(&lock).unwrap();
    older.lock().unwrap();
    std::fs::set_permissions(&lock, PermissionsExt::from_mode(0o644)).unwrap();

    let mut c = e.command();
    c.args(["submit", "-g", e.group, "--", "true"]);
    let mut submit = c
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let closed = within_10s(|| mode(&lock) == 0o600);
    // The daemon could be asked by now, if the lock were not the same file any more.
    std::thread::sleep(Duration::from_millis(300));
    let waits = submit.try_wait().unwrap().is_none();
    let unlocked = older.unlock();
    let o = ended_in_time(submit, "submit");
    assert!(closed, "the mode is {:o}", mode(&lock));
    assert!(waits, "it did not wait for the lock: {}", err(&o));
    unlocked.unwrap();
    assert_eq!(o.status.code(), Some(0), "{}", err(&o));
}

/// A folder that belongs neither to this user nor to root, if this system has one.
fn folder_of_somebody_else(e: &Env) -> Option<PathBuf> {
    // SAFETY: geteuid has no preconditions.
    let me = unsafe { libc::geteuid() };
    if me == 0 {
        let dir = e.home.join("theirs");
        std::fs::create_dir(&dir).unwrap();
        std::os::unix::fs::chown(&dir, Some(65534), Some(65534)).unwrap();
        return Some(dir);
    }
    let mut level = vec![PathBuf::from("/var").canonicalize().unwrap()];
    for _ in 0..5 {
        let entries = level.iter().filter_map(|d| std::fs::read_dir(d).ok());
        let dirs = entries.flatten().flatten().filter_map(|f| {
            let m = f.metadata().ok().filter(|m| m.is_dir())?;
            Some((f.path(), m.uid()))
        });
        let dirs: Vec<_> = dirs.collect();
        if let Some((dir, _)) = dirs.iter().find(|(_, uid)| ![0, me].contains(uid)) {
            return Some(dir.clone());
        }
        level = dirs.into_iter().map(|(dir, _)| dir).collect();
    }
    None
}

#[test]
fn a_folder_of_another_user_is_not_used() {
    let e = Env::new("theirs");
    let Some(theirs) = folder_of_somebody_else(&e) else {
        eprintln!("not tested: no folder of another user in /var");
        return;
    };
    let owner = format!("user {}", std::fs::metadata(&theirs).unwrap().uid());
    // The daemon's folder too, here behind a link of our own.
    std::os::unix::fs::symlink(&theirs, e.home.join("daemon")).unwrap();
    let commands: [&[&str]; 7] = [
        &["run", "--", "true"],
        &["submit", "--", "true"],
        &["wait", "0"],
        &["status"],
        &["log", "0"],
        &["cancel", "0"],
        &["daemon"],
    ];
    for (home, named) in [(&theirs, &theirs), (&e.home, &e.home.join("daemon"))] {
        for args in commands {
            let o = e
                .command()
                .env("QRUN_HOME", home)
                .args(args)
                .output_in_time();
            assert_one_error_line(&o, 125);
            let start = format!(
                "qrun: cannot use {}: it belongs to {owner}",
                named.display()
            );
            assert!(err(&o).starts_with(&start), "{args:?}: {}", err(&o));
        }
    }
    assert!(!e.home.join("lock").exists());
    if let Ok(mut inside) = std::fs::read_dir(&theirs) {
        // Only root can have made it, and then it was empty.
        assert!(!theirs.starts_with(&e.home) || inside.next().is_none());
    }
    // This one has nothing to do with a queue.
    let mut c = e.command();
    c.env("QRUN_HOME", &theirs).arg("instructions");
    assert_eq!(c.output_in_time().status.code(), Some(0));
}

/// The logs and results hold what a job printed and its command line.
#[test]
fn a_new_folder_for_logs_is_private_and_an_existing_one_is_not_changed() {
    let e = Env::new("logsmode");
    let logs = e.home.join("logs");
    let run = |umask: &str| {
        let caller = format!("umask {umask}; exec \"$@\"");
        let o = e.qrun_under(&["sh", "-c", &caller, "sh"], &["run", "--", "echo", "a"]);
        assert_eq!(o.status.code(), Some(0), "{}{}", out(&o), err(&o));
        assert_eq!(std::fs::read(log_path(&o)).unwrap(), b"a\n");
    };
    for umask in ["000", "022", "077"] {
        run(umask);
        assert_eq!(mode(&logs), 0o700, "umask {umask}");
        std::fs::remove_dir_all(&logs).unwrap();
    }

    let set_mode = |path, m| std::fs::set_permissions(path, PermissionsExt::from_mode(m)).unwrap();
    std::fs::create_dir(&logs).unwrap();
    set_mode(&logs, 0o755);
    run("077");
    assert_eq!(mode(&logs), 0o755);

    let elsewhere = e.home.join("elsewhere");
    std::fs::rename(&logs, &elsewhere).unwrap();
    std::os::unix::fs::symlink(&elsewhere, &logs).unwrap();
    set_mode(&elsewhere, 0o750);
    run("077");
    assert_eq!(mode(&elsewhere), 0o750);
    assert!(logs.is_symlink());
}

/// One line on stderr, nothing on stdout.
fn assert_one_error_line(o: &Output, code: i32) {
    assert_eq!(o.status.code(), Some(code), "{}", err(o));
    assert_eq!(out(o), "");
    assert_eq!(err(o).lines().count(), 1, "{}", err(o));
    assert!(err(o).starts_with("qrun: "), "{}", err(o));
}

/// The line for whoever meets a sandbox: it says why, what has to be done, and what not to do.
fn assert_blames_the_sandbox(o: &Output, reason: &str) {
    assert_one_error_line(o, 125);
    for part in [
        "a sandbox blocks qrun: ",
        reason,
        "qrun has to be allowed to run outside the sandbox",
        "do not run the job without qrun",
    ] {
        assert!(err(o).contains(part), "no {part:?}: {}", err(o));
    }
    assert!(!err(o).contains("terminal"), "{}", err(o));
    // The queue of its own that this gives is not what a command in a sandbox needs.
    assert!(!err(o).contains("QRUN_HOME"), "{}", err(o));
}

/// As the folder of somebody else: the reason is its mode, and starting another daemon would not help.
#[test]
fn a_socket_in_a_closed_folder_is_no_sandbox() {
    let e = Env::new("closed-sock");
    assert_eq!(e.qrun(&["status"]).status.code(), Some(0));
    let pid = e.daemon_pid();
    let mode = |m| {
        let mode = PermissionsExt::from_mode(m);
        std::fs::set_permissions(e.home.join("daemon"), mode).unwrap();
    };
    mode(0o000);
    let start = Instant::now();
    let outputs = [&["status"][..], &["run", "--", "true"]].map(|args| e.qrun(args));
    mode(0o700);
    assert!(start.elapsed() < Duration::from_secs(5), "it waited");
    for o in outputs {
        assert_one_error_line(&o, 125);
        assert!(err(&o).contains("cannot connect to "), "{}", err(&o));
        assert!(!err(&o).contains("sandbox"), "{}", err(&o));
    }
    assert_eq!(e.daemon_pid(), pid);
}

#[test]
fn a_daemon_that_cannot_be_started_is_one_line() {
    let e = Env::new("nodir");
    let daemon = e.home.join("daemon");
    std::fs::write(&daemon, "in the way").unwrap();
    for args in [&["status"][..], &["run", "--", "true"]] {
        let o = e.qrun(args);
        assert_one_error_line(&o, 125);
        let reason = format!("cannot create {}: ", daemon.display());
        assert!(err(&o).contains(&reason), "{}", err(&o));
        // It cannot be there.
        assert!(!err(&o).contains("daemon.log"), "{}", err(&o));
    }
    // Not even the directory above can be created.
    let o = e
        .command()
        .arg("status")
        .env("QRUN_HOME", daemon.join("x"))
        .output()
        .unwrap();
    assert_one_error_line(&o, 125);
    assert!(!err(&o).contains("daemon.log"), "{}", err(&o));
}

/// The daemon starts and ends at once: the reason it logged is the one that is printed.
#[test]
fn a_daemon_that_fails_gives_its_reason() {
    let e = Env::new("fails");
    std::fs::create_dir_all(e.daemon_file("pueue.yml")).unwrap();
    let o = e.qrun(&["status"]);
    assert_one_error_line(&o, 125);
    assert!(
        err(&o).contains("cannot write the daemon's config: "),
        "{}",
        err(&o)
    );
    let log = format!(", log {}\n", e.daemon_file("daemon.log").display());
    assert!(err(&o).ends_with(&log), "{}", err(&o));
}

#[test]
fn tests_with_the_same_name_share_no_home() {
    let (a, b) = (Env::new("twin"), Env::new("twin"));
    assert_ne!(a.home, b.home);
    drop(a);
    assert!(b.home.join("config.toml").exists());
}

#[test]
fn a_socket_path_that_is_too_long_is_one_line() {
    let e = Env::new("long");
    let home = e.home.join("x".repeat(100));
    let o = e
        .command()
        .arg("status")
        .env("QRUN_HOME", &home)
        .output()
        .unwrap();
    assert_one_error_line(&o, 125);
    assert!(err(&o).contains("too long"), "{}", err(&o));
    assert!(!home.exists());
}

/// What a second `qrun daemon` prints. No number: whoever reads it can be in another container.
fn another_daemon(e: &Env) -> String {
    format!(
        "qrun: another daemon is running, perhaps in another container (its process id there is in {})\n",
        e.daemon_file("daemon.lock").canonicalize().unwrap().display()
    )
}

#[test]
fn a_second_daemon_gives_up() {
    let e = Env::new("two");
    // A new daemon ends the jobs of a dead one. This one is not dead.
    let id = e.submit("test", &format!("{}; sleep 60; true", e.note_group("a")));
    let group = e.job_group("a");
    e.wait_for_state(&id, "Running");
    let first = e.daemon_pid().unwrap();
    let start = Instant::now();
    let o = e.qrun(&["daemon"]);
    assert!(
        start.elapsed() >= Duration::from_secs(5),
        "it gave up early"
    );
    assert_eq!(o.status.code(), Some(125));
    assert_eq!(err(&o), another_daemon(&e));
    assert_eq!(e.daemon_pid(), Some(first));
    assert_eq!(e.task_state(&id).as_deref(), Some("Running"));
    assert!(!group.processes().is_empty(), "its job was ended");
    assert_eq!(e.qrun(&["status"]).status.code(), Some(0));
}

/// After a SIGKILL `pueue.pid` stays behind, and its number can come to belong to any process.
#[test]
fn a_leftover_pid_file_does_not_stop_the_daemon() {
    let e = Env::new("pid");
    std::fs::create_dir_all(e.home.join("daemon")).unwrap();
    let own = std::process::id().to_string();
    std::fs::write(e.daemon_file("pueue.pid"), &own).unwrap();
    std::fs::write(e.daemon_file("daemon.lock"), &own).unwrap();
    assert_eq!(e.daemon_pid(), None);
    let o = e.qrun(&["status"]);
    assert_eq!(o.status.code(), Some(0), "{}", err(&o));
    assert!(e.daemon_pid().is_some());
}

/// `qrun daemon` works by hand, too, and is ended by SIGTERM.
#[test]
fn the_daemon_runs_in_the_foreground() {
    let e = Env::new("fg");
    let mut c = e.command();
    c.arg("daemon");
    let daemon = Background::start(c);
    let pid = daemon.0.as_ref().unwrap().id().to_string();
    assert!(within_10s(|| e.daemon_file("socket").exists()));
    let o = e.run(&[], &["echo", "hi"]);
    assert_eq!(o.status.code(), Some(0), "{}", err(&o));
    assert_eq!(e.daemon_pid(), Some(pid.clone()));
    signal(&pid, "-TERM");
    assert_eq!(daemon.output().status.code(), Some(0));
}

/// The process group of a job. What is left of it is ended when this is dropped, so a test keeps it as long as the job
/// is to run.
#[must_use = "the job is killed when this is dropped"]
struct JobGroup(String);

impl JobGroup {
    /// The ids of its live processes, with their command lines.
    fn commands(&self) -> Vec<(String, String)> {
        let o = Command::new("ps")
            .args(["-A", "-o", "pgid=,pid=,stat=,command="])
            .output()
            .unwrap();
        out(&o)
            .lines()
            .map(|l| l.split_whitespace().collect::<Vec<_>>())
            .filter(|f| f[0] == self.0 && !f[2].starts_with('Z'))
            .map(|f| (f[1].to_string(), f[3..].join(" ")))
            .collect()
    }

    /// The ids of its live processes.
    fn processes(&self) -> Vec<String> {
        self.commands().into_iter().map(|(pid, _)| pid).collect()
    }

    /// How many `sleep` of a job run. Beside them there can be one shell more than the script has: not every `sh`
    /// turns into the last command of its script.
    fn sleeps(&self) -> usize {
        let commands = self.commands();
        let sleeps = commands.iter().filter(|(_, c)| c.starts_with("sleep "));
        sleeps.count()
    }

    fn both_sleep(&self) -> bool {
        self.sleeps() == 2
    }
}

impl Drop for JobGroup {
    fn drop(&mut self) {
        for pid in self.processes() {
            let _ = Command::new("kill").args(["-KILL", &pid]).status();
        }
    }
}

/// What the tests of a daemon that died need.
impl Env {
    /// The start of a script that says which process group its job has.
    fn note_group(&self, name: &str) -> String {
        let file = self.home.join(name);
        // Not `$$`, which on Linux can be a child of the job's first process.
        format!("echo $(ps -o pgid= -p $$) >{}", file.display())
    }

    fn job_group(&self, name: &str) -> JobGroup {
        let mut pgid = String::new();
        let noted = within_10s(|| {
            pgid = std::fs::read_to_string(self.home.join(name)).unwrap_or_default();
            pgid.ends_with('\n')
        });
        assert!(
            noted,
            "job {name} has not started; {}",
            self.what_became("")
        );
        // A shell that could not start `ps` has noted an empty line.
        let known = pgid.trim().parse::<i32>().is_ok();
        assert!(known, "job {name} has noted {pgid:?} as its group");
        JobGroup(pgid.trim().to_string())
    }

    /// Wait until so many `sleep` run in the process group of a job. If they do not, the message says what became of
    /// the job.
    fn wait_for_sleeps(&self, group: &JobGroup, number: usize) {
        if within_10s(|| group.sleeps() == number) {
            return;
        }
        panic!(
            "{} and not {number} sleep in group {} after 10s; {}",
            group.sleeps(),
            group.0,
            self.what_became(&group.0)
        );
    }

    /// For the message of a test that fails: state and output of its tasks, and the processes that name its folder or
    /// are in this group.
    fn what_became(&self, group: &str) -> String {
        let state = self.state();
        let tasks = state["tasks"].as_object().into_iter().flatten();
        let tasks = tasks.map(|(_, task)| {
            let id = number(task);
            let printed = out(&self.qrun(&["log", "--print", id]));
            format!(
                "task {id} is {} and has printed {printed:?}; ",
                task["status"]
            )
        });
        let tasks: String = tasks.collect();
        let home = self.home.to_str().unwrap();
        let run = listed(|n, l| n.first() == Some(&group) || l.contains(home));
        format!("{tasks}these run:\n{run}")
    }

    /// Kill the daemon, so that it cannot stop its jobs. Returns once it is gone.
    fn crash(&self) {
        let pid = self.daemon_pid().expect("a running daemon");
        signal(&pid, "-KILL");
        assert!(within_10s(|| process(&pid).is_none()), "still running");
    }

    /// A script that prints `alone` if nothing is left of the process group noted under `name`, and otherwise what
    /// it saw: group, process, parent, state, flags and command. No single quote is in it, for `run_beside`.
    fn check_alone(&self, name: &str) -> String {
        format!(
            "ps -A -o pgid=,pid=,ppid=,stat=,flags=,command= | awk -v g=\"$(cat {}/{name})\" \
             \"\\$1 == g && \\$4 !~ /^Z/ {{ print \\\"left of {name}:\\\", \\$0; n = 1 }} \
             END {{ if (!n) print \\\"alone\\\" }}\"",
            self.home.display()
        )
    }

    fn assert_wait(&self, id: &str, code: i32, text: &str) {
        let o = self.qrun(&["wait", id]);
        assert_eq!(o.status.code(), Some(code), "{}{}", out(&o), err(&o));
        assert!(out(&o).contains(text), "{}", out(&o));
    }
}

const KILLED: &str = " killed (exit 137), ";

/// Both `run` are blocked when the daemon is killed, and start it again.
#[test]
fn a_job_is_ended_before_the_next_one_starts_after_a_crash() {
    let e = Env::new("crash");
    assert_eq!(e.qrun(&["status"]).status.code(), Some(0));
    let script = format!("{}; sleep 60 & sleep 61; true", e.note_group("a"));
    let (first, first_id) = e.run_beside(&script);
    let group = e.job_group("a");
    assert!(within_10s(|| group.both_sleep()), "the job does not run");
    let (second, _) = e.run_beside(&e.check_alone("a"));
    e.crash();

    let o = first.output();
    assert_eq!(o.status.code(), Some(137), "{}{}", out(&o), err(&o));
    assert!(out(&o).contains(KILLED), "{}", out(&o));
    let o = second.output();
    assert_eq!(o.status.code(), Some(0), "{}{}", out(&o), err(&o));
    assert!(out(&o).contains("\nalone\n"), "{}", out(&o));
    assert_eq!(group.processes(), [""; 0]);
    e.assert_wait(&first_id, 137, KILLED);
}

/// `QRUN_HOME` can be a project that has a `daemon/jobs/` of its own.
#[test]
fn folders_of_somebody_else_stay_beside_that_of_a_dead_daemon() {
    let e = Env::new("notours");
    // So many that one of them is listed before that of the daemon, in whatever order.
    let mut names: Vec<_> = (0..20).map(|i| format!("release-1.2.{i}")).collect();
    names.push("old.ended".into());
    let files: Vec<_> = names
        .iter()
        .map(|name| e.daemon_file("jobs").join(name).join("main.rs"))
        .collect();
    for file in &files {
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, "mine").unwrap();
    }
    let assert_there = || {
        for file in &files {
            let text = std::fs::read_to_string(file).unwrap_or_default();
            assert_eq!(text, "mine", "{}", file.display());
        }
    };
    let first = e.submit("test", &format!("{}; sleep 60; true", e.note_group("a")));
    let left = e.job_group("a");
    e.wait_for_state(&first, "Running");
    assert_there();
    e.crash();

    // The next daemon ends the job of the one before, and starts this one.
    let work = in_own_group(&format!("{}; sleep 60; true", e.note_own_group("c")));
    let script = format!("{}; {}; {work}", e.check_alone("a"), e.note_group("b"));
    let second = e.submit_bash("test", &script);
    let [job, other] = ["b", "c"].map(|name| e.job_group(name));
    assert_eq!(left.processes(), [""; 0]);
    assert_there();
    let dirs = std::fs::read_dir(e.daemon_file("jobs")).unwrap();
    assert_eq!(dirs.count(), names.len() + 1);
    // What has a process group of its own is found only with the record of the job.
    e.end_job(&second, "cancel");
    assert_eq!(job.processes(), [""; 0]);
    assert_eq!(other.processes(), [""; 0]);
    e.assert_wait(&second, 137, "\nalone\n");
    e.assert_wait(&first, 137, KILLED);
    assert_there();
}

/// A script that runs `script` in a process group of its own, as `timeout` below a shell and cargo-nextest
/// do, and waits for it. For `bash`, because the `sh` of Ubuntu ignores `set -m` without a terminal.
fn in_own_group(script: &str) -> String {
    format!("set -m; ({script}) & wait; true")
}

impl Env {
    /// `note_group` for a part of a script in brackets, where `$$` still is the shell around it.
    fn note_own_group(&self, name: &str) -> String {
        let file = self.home.join(name);
        format!("sh -c 'echo $(ps -o pgid= -p $$)' >{}", file.display())
    }

    fn submit_bash(&self, group: &str, script: &str) -> String {
        let o = self.qrun(&["submit", "-g", group, "--", "bash", "-c", script]);
        assert_eq!(o.status.code(), Some(0), "{}", err(&o));
        out(&o).trim().to_string()
    }

    /// End a running job with `cancel`, or by a signal to the daemon.
    fn end_job(&self, id: &str, how: &str) {
        if how == "cancel" {
            let o = self.qrun(&["cancel", id]);
            assert_eq!(o.status.code(), Some(0), "{}{}", out(&o), err(&o));
            assert_eq!(out(&o), format!("qrun: cancelled task {id}\n"));
        } else {
            let pid = self.daemon_pid().expect("a running daemon");
            signal(&pid, how);
            assert!(within_10s(|| process(&pid).is_none()), "still running");
        }
    }
}

/// Starts a command with a session of its own.
const SETSID: &str = if cfg!(target_os = "macos") {
    "perl -MPOSIX -e 'POSIX::setsid(); exec @ARGV'"
} else {
    "setsid"
};

const ENDS: [&str; 3] = ["cancel", "-TERM", "-KILL"];

/// It goes on starting processes while it is ended, and there is a group in the group.
#[test]
fn a_job_is_ended_with_what_has_a_process_group_of_its_own() {
    std::thread::scope(|s| {
        for how in ENDS {
            s.spawn(move || {
                let e = Env::new(&format!("own{how}"));
                let busy = "while :; do sleep 0.01 & sleep 0.01; done";
                let inner = in_own_group(&format!("{}; {busy}", e.note_own_group("c")));
                let outer = in_own_group(&format!("{}; {inner}", e.note_own_group("b")));
                let script = format!("{}; {outer}", e.note_group("a"));
                let id = e.submit_bash("test", &script);
                let groups = ["a", "b", "c"].map(|name| e.job_group(name));
                let ids: BTreeSet<&str> = groups.iter().map(|g| g.0.as_str()).collect();
                assert_eq!(ids.len(), 3, "not in groups of their own");
                let check = ["a", "b", "c"].map(|name| e.check_alone(name)).join("; ");
                let next = e.submit("test", &check);

                e.end_job(&id, how);
                e.assert_wait(&next, 0, "\nalone\nalone\nalone\n");
                e.assert_wait(&id, 137, KILLED);
                for g in &groups {
                    assert_eq!(g.processes(), [""; 0], "{how}");
                }
            });
        }
    });
}

/// Each of its processes starts the next one and ends, so one that was just found is often gone, and what
/// it has started is known only by the leader of its group.
#[test]
fn a_job_whose_processes_start_the_next_one_and_end_is_ended() {
    std::thread::scope(|s| {
        for how in ENDS {
            s.spawn(move || {
                let e = Env::new(&format!("chain{how}"));
                let marks = e.home.join("marks");
                let script = format!(
                    "{}; c() {{ echo x >>'{}'; sleep 0.001; [ $SECONDS -lt 20 ] && c & }}; c; sleep 22",
                    e.note_own_group("c"),
                    marks.display()
                );
                let id = e.submit_bash("test", &in_own_group(&script));
                let job = e.job_group("c");
                let count = || std::fs::read(&marks).unwrap_or_default().len();
                assert!(within_10s(|| count() > 20), "not started");
                let next = e.submit("test", &e.check_alone("c"));

                e.end_job(&id, how);
                e.assert_wait(&next, 0, "\nalone\n");
                let before = count();
                std::thread::sleep(Duration::from_millis(300));
                assert_eq!(count(), before, "{how}: it goes on");
                assert_eq!(job.processes(), [""; 0], "{how}");
            });
        }
    });
}

/// macOS sends SIGHUP and SIGCONT to a group in which something is stopped when a process of it ends that launchd
/// has inherited, also if it did so only because its parent was ended first. The job must not go on by that.
#[test]
fn a_job_does_not_go_on_while_it_is_ended() {
    let scripts = [("(sleep 60 &); sleep 61", 2), ("sh -c 'sleep 60; true'", 1)];
    std::thread::scope(|s| {
        for (n, how) in (0..4).flat_map(|n| ENDS.map(|how| (n, how))) {
            s.spawn(move || {
                let e = Env::new(&format!("hup{n}{how}"));
                let marks = e.home.join("marks");
                let (work, sleeps) = scripts[n % 2];
                let script = format!(
                    "{}; trap \"echo x >>'{}'\" HUP; {}; echo x >>'{}'",
                    e.note_own_group("a"),
                    marks.display(),
                    work,
                    marks.display()
                );
                let script = match n {
                    0 | 1 => format!("{script}; exit 0"),
                    _ => in_own_group(&script),
                };
                let id = e.submit_bash("test", &script);
                let group = e.job_group("a");
                e.wait_for_sleeps(&group, sleeps);
                let next = e.submit("test", &e.check_alone("a"));

                e.end_job(&id, how);
                e.assert_wait(&next, 0, "\nalone\n");
                e.assert_wait(&id, 137, KILLED);
                assert!(!marks.exists(), "{n} {how}: it went on");
            });
        }
    });
}

/// The other group is a long row of processes, each one started by the one before it and ended before that one. Once
/// the first process of the job has ended the next job can start, so nothing of the row may be left then.
#[test]
fn what_has_left_the_group_of_a_job_is_ended_before_the_rest() {
    let e = Env::new("row");
    let ready = e.home.join("ready");
    let row = format!(
        "{}; trap '' HUP; row() {{ if [ $1 = 0 ]; then echo >'{}'; sleep 60; else (row $(($1 - 1))); fi; sleep 60; }}; row 40",
        e.note_own_group("b"),
        ready.display()
    );
    let script = format!(
        "{}; (sleep 60 &); {}",
        e.note_group("a"),
        in_own_group(&row)
    );
    let id = e.submit_bash("test", &script);
    assert!(within_10s(|| ready.exists()), "not started");
    let groups = ["a", "b"].map(|name| e.job_group(name));
    let [first, row] = [0, 1].map(|n| groups[n].0.parse::<i32>().unwrap());
    let next = e.submit("test", &e.check_alone("b"));

    let left = std::thread::spawn(move || {
        let limit = Instant::now() + Duration::from_secs(10);
        let lives = |p: &Process| p.state != State::Ended;
        while tree::look(first).is_some_and(|p| lives(&p)) && Instant::now() < limit {}
        let left = tree::all().unwrap();
        left.iter().filter(|p| p.group == row && lives(p)).count()
    });
    e.end_job(&id, "cancel");
    assert_eq!(left.join().unwrap(), 0);
    e.assert_wait(&next, 0, "\nalone\n");
    e.assert_wait(&id, 137, KILLED);
}

/// A job that it has queued, the job beside it, what it has detached in one of two ways, and the daemon of
/// another `QRUN_HOME` that it has started: on Linux without systemd that is below it while it starts.
#[test]
fn what_is_not_part_of_a_job_is_not_ended_with_it() {
    let session = SETSID;
    std::thread::scope(|s| {
        for how in ENDS {
            s.spawn(move || {
                let e = Env::new(&format!("not{how}"));
                let other = Env::new(&format!("oth{how}"));
                let qrun = env!("CARGO_BIN_EXE_qrun");
                let note = e.note_group("queued");
                std::fs::write(e.home.join("queued.sh"), format!("{note}; sleep 60; true"))
                    .unwrap();
                let detached = e.home.join("detached");
                let script = format!(
                    "{qrun} submit -g queued -- sh '{home}/queued.sh'
                     QRUN_HOME='{other}' {qrun} submit -g test -- sleep 60
                     ({session} sleep 60) >/dev/null 2>&1 & echo $! >'{detached}'
                     set -m; (sleep 60 >/dev/null 2>&1 & ps -o pgid= -p $! >'{orphan}'); set +m
                     sleep 1; {note}; sleep 60; true",
                    home = e.home.display(),
                    other = other.home.display(),
                    detached = detached.display(),
                    orphan = e.home.join("orphan").display(),
                    note = e.note_own_group("a"),
                );
                let beside = format!("{}; sleep 60; true", e.note_group("beside"));
                e.submit("beside", &beside);
                let id = e.submit_bash("test", &in_own_group(&script));
                let job = e.job_group("a");
                let detached = e.job_group("detached");
                let orphan = e.job_group("orphan");
                assert_ne!(orphan.0, job.0);
                let queued = e.job_group("queued");
                let beside = e.job_group("beside");
                let daemon = other.daemon_pid().expect("the other daemon");
                assert!(within_10s(
                    || other.task_state("0").as_deref() == Some("Running")
                ));

                e.end_job(&id, how);
                e.assert_wait(&id, 137, KILLED);
                assert_eq!(job.processes(), [""; 0], "{how}");
                assert_eq!(detached.processes(), [detached.0.as_str()], "{how}");
                assert_eq!(orphan.processes().len(), 1, "{how}");
                assert_eq!(other.daemon_pid(), Some(daemon), "{how}");
                assert_eq!(other.task_state("0").as_deref(), Some("Running"), "{how}");
                // The end of their own daemon ends these two as well.
                if how == "cancel" {
                    assert!(!queued.processes().is_empty());
                    assert!(!beside.processes().is_empty());
                }
            });
        }
    });
}

/// The process that leads the detached session has ended, and so has one that leads a group in the session of the
/// job. The job never asks for their exit codes, so both can still be seen. What the first one has started goes on,
/// and is not left stopped; what the second one has started is ended.
#[test]
fn the_leader_of_a_session_or_group_can_have_ended_before_the_job_is_ended() {
    std::thread::scope(|s| {
        for how in ENDS {
            s.spawn(move || {
                let e = Env::new(&format!("led{how}"));
                let [detached, group] = ["detached", "group"].map(|name| {
                    let marks = e.home.join(format!("{name}.marks"));
                    // The leader ends once the job has become a program that waits for nobody.
                    let script = format!(
                        "{}; c() {{ echo x >>'{}'; sleep 0.001; [ $SECONDS -lt 40 ] && c & }}; c; sleep 1",
                        e.note_own_group(name),
                        marks.display()
                    );
                    std::fs::write(e.home.join(format!("{name}.sh")), script).unwrap();
                    marks
                });
                let home = e.home.display();
                let id = e.submit_bash(
                    "test",
                    &format!(
                        "({SETSID} bash '{home}/detached.sh') >/dev/null 2>&1 &
                         set -m; bash '{home}/group.sh' >/dev/null 2>&1 & set +m
                         exec sleep 60"
                    ),
                );
                let [session, led] = ["detached", "group"].map(|name| e.job_group(name));
                let ended = |pid: &str| {
                    let o = Command::new("ps").args(["-o", "stat=", "-p", pid]).output();
                    out(&o.unwrap()).trim().starts_with('Z')
                };
                assert!(within_10s(|| ended(&session.0) && ended(&led.0)), "{how}");
                let count = |marks| std::fs::read(marks).unwrap_or_default().len();

                e.end_job(&id, how);
                e.assert_wait(&id, 137, KILLED);
                assert_eq!(led.processes(), [""; 0], "{how}");
                let before = (count(&detached), count(&group));
                assert!(
                    within_10s(|| count(&detached) > before.0 + 20),
                    "{how}: it does not go on"
                );
                assert_eq!(count(&group), before.1, "{how}: it goes on");
            });
        }
    });
}

/// The command is part of what it ends, and must neither stop nor end itself.
#[test]
fn a_job_can_cancel_itself_from_a_process_group_of_its_own() {
    let e = Env::new("itself");
    let cancel = format!(
        "{} cancel 0 >'{}/said' 2>&1",
        env!("CARGO_BIN_EXE_qrun"),
        e.home.display()
    );
    let script = format!("{}; {}", e.note_group("a"), in_own_group(&cancel));
    assert_eq!(e.submit_bash("test", &format!("{script}; sleep 60")), "0");
    let next = e.submit("test", &e.check_alone("a"));
    e.assert_wait(&next, 0, "\nalone\n");
    e.assert_wait("0", 137, KILLED);
    let said = || std::fs::read_to_string(e.home.join("said")).unwrap();
    assert!(
        within_10s(|| said() == "qrun: cancelled task 0\n"),
        "{}",
        said()
    );
}

/// A `cancel` that was killed at the wrong moment leaves the job stopped.
#[test]
fn a_job_that_was_left_stopped_can_be_cancelled() {
    let e = Env::new("stopped");
    let work = in_own_group(&format!("{}; sleep 60; true", e.note_own_group("b")));
    let id = e.submit_bash("test", &format!("{}; {work}", e.note_group("a")));
    let groups = ["a", "b"].map(|name| e.job_group(name));
    for pid in groups.iter().flat_map(JobGroup::processes) {
        signal(&pid, "-STOP");
    }
    e.end_job(&id, "cancel");
    for g in &groups {
        assert_eq!(g.processes(), [""; 0]);
    }
}

/// One answer of the daemon takes longer than `cancel` waits for a job to be found. It is a different one each time,
/// among them the one that says whether the job still runs, when `cancel` has already found it.
#[test]
fn a_slow_answer_does_not_keep_cancel_from_ending_all_of_a_job() {
    std::thread::scope(|s| {
        for nth in 1..=4 {
            s.spawn(move || {
                let e = Env::new(&format!("slow{nth}"));
                let script = format!("{}; sleep 60; true", e.note_own_group("b"));
                let id = e.submit_bash("test", &in_own_group(&script));
                let group = e.job_group("b");
                let next = e.submit("test", &e.check_alone("b"));
                let called = e.before_last_request(&vec!["Status"; nth], || {
                    std::thread::sleep(Duration::from_millis(700));
                });
                e.end_job(&id, "cancel");
                assert!(*called.lock().unwrap(), "{nth}");
                e.assert_wait(&next, 0, "\nalone\n");
                assert_eq!(group.processes(), [""; 0], "{nth}");
            });
        }
    });
}

/// On a busy machine a job can take long to record itself, and do so only when `cancel` has stopped looking for it.
/// Here the record is taken away, and comes back when `cancel` asks the daemon to stop or kill the job, which then
/// starts something in a process group of its own.
#[test]
fn a_job_that_records_itself_late_is_ended_as_a_whole() {
    let e = Env::new("laterec");
    let go = e.home.join("go");
    let work = in_own_group(&format!("{}; sleep 60; true", e.note_own_group("b")));
    let id = e.submit_bash(
        "test",
        &format!(
            "{}; while [ ! -e '{}' ]; do sleep 0.01; done; {work}",
            e.note_group("a"),
            go.display()
        ),
    );
    let first = e.job_group("a");
    let dirs = std::fs::read_dir(e.daemon_file("jobs")).unwrap();
    let mut records = dirs.map(|d| d.unwrap().path().join(&first.0));
    let record = records.find(|r| r.exists()).expect("a record");
    let away = e.home.join("record");
    std::fs::rename(&record, &away).unwrap();
    let noted = e.home.join("b");
    let called = e.before_request("TaskIds", move || {
        std::fs::rename(away, record).unwrap();
        std::fs::write(go, "").unwrap();
        let started = || std::fs::read_to_string(&noted).is_ok_and(|s| s.ends_with('\n'));
        assert!(within_10s(started), "not started");
    });
    e.end_job(&id, "cancel");
    assert!(*called.lock().unwrap());
    let group = e.job_group("b");
    assert_ne!(group.0, first.0);
    assert_eq!(group.processes(), [""; 0]);
    e.assert_wait(&id, 137, KILLED);
}

/// What has a process group of its own is found only with the record.
#[test]
fn if_the_record_of_a_job_cannot_be_read_only_its_process_group_is_ended() {
    let e = Env::new("badrec");
    let work = in_own_group(&format!("{}; sleep 60; true", e.note_own_group("b")));
    let id = e.submit_bash("test", &format!("{}; {work}", e.note_group("a")));
    let [first, other] = ["a", "b"].map(|name| e.job_group(name));
    let dirs = std::fs::read_dir(e.daemon_file("jobs")).unwrap();
    let mut records = dirs.map(|d| d.unwrap().path().join(&first.0));
    let record = records.find(|r| r.exists()).expect("a record");
    std::fs::write(record, "nonsense").unwrap();
    e.end_job(&id, "cancel");
    assert_eq!(first.processes(), [""; 0]);
    assert_ne!(other.processes(), [""; 0]);
    e.assert_wait(&id, 137, KILLED);
}

/// Nobody waits, and by the time of the next command the first process of the job has ended.
#[test]
fn the_next_command_ends_what_a_crash_left() {
    for leader_ends in [false, true] {
        let e = Env::new(&format!("crash2-{leader_ends}"));
        let script = format!("{}; sleep 60 & sleep 61; true", e.note_group("a"));
        let first = e.submit("test", &script);
        let second = e.submit("test", &e.check_alone("a"));
        let group = e.job_group("a");
        assert!(within_10s(|| group.both_sleep()), "the job does not run");
        e.crash();
        if leader_ends {
            signal(&group.0, "-KILL");
            assert!(within_10s(|| !group.processes().contains(&group.0)));
            assert!(group.both_sleep(), "the rest of the job is gone, too");
        }
        assert_eq!(e.qrun(&["status"]).status.code(), Some(0));
        assert_eq!(group.processes(), [""; 0]);
        e.assert_wait(&second, 0, "\nalone\n");
        e.assert_wait(&first, 137, KILLED);
    }
}

/// The daemon died after it had started the job and before it had saved that.
#[test]
fn a_job_that_had_started_does_not_run_again_after_a_crash() {
    let e = Env::new("once");
    let ran = e.home.join("ran").display().to_string();
    let script = format!("echo x >>{ran}; {}; sleep 60; true", e.note_group("a"));
    let first = e.submit("test", &script);
    let second = e.submit("test", "echo second");
    let group = e.job_group("a");
    e.wait_for_state(&first, "Running");
    e.crash();
    let mut state = e.state();
    let status = &mut state["tasks"][&first]["status"];
    let enqueued_at = status["Running"]["enqueued_at"].clone();
    assert!(enqueued_at.is_string(), "{status}");
    *status = serde_json::json!({"Queued": {"enqueued_at": enqueued_at}});
    let file = std::fs::File::create(e.daemon_file("state.json")).unwrap();
    serde_json::to_writer(&file, &state).unwrap();
    let before = std::time::SystemTime::now() - Duration::from_secs(60);
    file.set_modified(before).unwrap();

    e.assert_wait(&second, 0, "\nsecond\n");
    e.assert_wait(&first, 137, KILLED);
    assert_eq!(group.processes(), [""; 0]);
    assert_eq!(std::fs::read_to_string(&ran).unwrap(), "x\n");
}

/// pueue panics when it cannot create the file for a job's output. It removes its socket and
/// `pueue.pid` then, and leaves the jobs running.
#[test]
fn a_job_is_ended_after_a_panic_of_the_daemon() {
    let e = Env::new("panic");
    let script = format!("{}; sleep 60 & sleep 61; true", e.note_group("a"));
    let first = e.submit("test", &script);
    let second = e.submit("test", &e.check_alone("a"));
    let group = e.job_group("a");
    let pid = e.daemon_pid().unwrap();
    let logs = e.daemon_file("task_logs");
    let set_mode = |m| std::fs::set_permissions(&logs, std::fs::Permissions::from_mode(m)).unwrap();
    set_mode(0o500);
    // Not through qrun, which would start the next daemon while the directory cannot be used.
    let mut client = e.connect();
    let add = AddRequest {
        command: "true".into(),
        path: e.home.clone(),
        envs: own_variables().collect(),
        group: "default".into(),
        ..AddRequest::default()
    };
    client.send_request(add).unwrap();
    let ended = within_10s(|| process(&pid).is_none());
    set_mode(0o700);
    assert!(ended, "the daemon did not panic");
    assert!(!e.daemon_file("pueue.pid").exists());
    assert!(group.both_sleep(), "the job is gone");

    assert_eq!(e.qrun(&["status"]).status.code(), Some(0));
    assert_eq!(group.processes(), [""; 0]);
    e.assert_wait(&second, 0, "\nalone\n");
    e.assert_wait(&first, 137, KILLED);
}

/// What the tests of a queue file that cannot be read need.
impl Env {
    /// The files kept in the daemon's directory, without links as the daemon names them. macOS has one in the path of
    /// the temporary folder.
    fn kept(&self) -> Vec<PathBuf> {
        let dir = self.home.join("daemon").canonicalize().unwrap();
        let dir = std::fs::read_dir(dir).unwrap();
        let mut paths: Vec<_> = dir.map(|f| f.unwrap().path()).collect();
        paths.retain(|p| p.to_str().unwrap().contains("/state.json.unreadable-"));
        paths.sort();
        paths
    }
}

fn assert_kept_line(o: &Output, kept: &Path) {
    let line = "qrun: the queue could not be read and is empty now; the old file is kept as";
    assert_eq!(err(o), format!("{line} {}\n", kept.display()));
}

#[test]
fn a_queue_file_that_cannot_be_read_is_kept_and_named_once() {
    let e = Env::new("damaged");
    let script = format!("{}; sleep 60 & sleep 61; true", e.note_group("a"));
    let first = e.submit("test", &script);
    let second = e.submit("test", "echo second");
    let group = e.job_group("a");
    assert!(within_10s(|| group.both_sleep()), "the job does not run");
    e.crash();
    std::fs::write(e.daemon_file("state.json"), "{\"tasks\": ").unwrap();

    let o = e.qrun(&["status"]);
    let kept = e.kept();
    assert_eq!(kept.len(), 1, "{kept:?}");
    assert_eq!(o.status.code(), Some(0), "{}", err(&o));
    assert_eq!(out(&o), "qrun: queue empty\n");
    assert_kept_line(&o, &kept[0]);
    let text = std::fs::read_to_string(&kept[0]).unwrap();
    assert_eq!(text, "{\"tasks\": ");
    // Nothing of the job is left, and the next one does not take its id.
    assert_eq!(group.processes(), [""; 0]);
    let pattern = e.daemon_file("state.json.unreadable-*");
    for id in [&first, &second] {
        let o = e.qrun(&["wait", id]);
        assert_one_error_line(&o, 125);
        let line = format!(
            "qrun: task {id} is gone and may have run: it was cancelled, already removed, or in a queue that \
             could not be read, kept as {}\n",
            pattern.display()
        );
        assert_eq!(err(&o), line);
    }
    // Nobody has queued this one.
    let never = "qrun: task 77 is gone (cancelled or already removed?)\n";
    assert_eq!(err(&e.qrun(&["wait", "77"])), never);
    let o = e.qrun(&["status"]);
    assert_eq!((o.status.code(), err(&o)), (Some(0), String::new()));
    let third = e.submit("test", "echo third");
    let id = |s: &str| s.parse::<u64>().unwrap();
    assert!(id(&third) > id(&second) && id(&second) > id(&first));
    e.assert_wait(&third, 0, "\nthird\n");

    // Another one does not replace the first. The daemon has ended by itself this time.
    e.stop_daemon();
    std::fs::write(e.daemon_file("state.json"), "").unwrap();
    let o = e.run(&[], &["sh", "-c", "exit 3"]);
    assert_eq!(o.status.code(), Some(3), "{}{}", out(&o), err(&o));
    assert_eq!(e.kept().len(), 2);
    assert_eq!(e.kept()[0], kept[0]);
    let named = format!("kept as {}\n", e.kept()[1].display());
    assert_eq!(err(&o).matches(&named).count(), 1, "{}", err(&o));
    e.stop_daemon();
    let o = e.qrun(&["status"]);
    assert_eq!((o.status.code(), err(&o)), (Some(0), String::new()));
    assert_eq!(e.kept().len(), 2);
}

#[test]
fn a_missing_queue_file_is_not_an_error() {
    let e = Env::new("noqueue");
    let first = e.submit("test", "true");
    e.assert_wait(&first, 0, " ok (exit 0), ");
    e.stop_daemon();
    std::fs::remove_file(e.daemon_file("state.json")).unwrap();
    let o = e.qrun(&["status"]);
    assert_eq!((o.status.code(), err(&o)), (Some(0), String::new()));
    assert_eq!(out(&o), "qrun: queue empty\n");
    assert_eq!(e.kept(), [""; 0].map(PathBuf::from));
}

/// The daemon renames the file, and then cannot start. Nobody else would tell of it.
#[test]
fn a_kept_queue_file_is_named_although_the_daemon_fails() {
    let e = Env::new("damaged2");
    std::fs::create_dir_all(e.daemon_file("pueue.yml")).unwrap();
    std::fs::write(e.daemon_file("state.json"), "").unwrap();
    let o = e.qrun(&["status"]);
    assert_eq!(o.status.code(), Some(125));
    let text = err(&o);
    let lines: Vec<_> = text.lines().collect();
    assert_eq!(lines.len(), 2, "{text}");
    assert_eq!(e.kept().len(), 1);
    let name = e.kept()[0].display().to_string();
    assert!(lines[0].ends_with(&name), "{text}");
    assert!(lines[1].contains("cannot write the daemon's config: "));
}

/// The first start after the crash ends the job, and then fails.
#[test]
fn a_job_is_killed_also_when_the_start_after_the_crash_fails() {
    let e = Env::new("crash3");
    let first = e.submit("test", &format!("{}; sleep 60; true", e.note_group("a")));
    let second = e.submit("test", "echo second");
    let group = e.job_group("a");
    e.wait_for_state(&first, "Running");
    e.crash();
    let config = e.daemon_file("pueue.yml");
    std::fs::remove_file(&config).unwrap();
    std::fs::create_dir(&config).unwrap();
    let o = e.qrun(&["status"]);
    assert_one_error_line(&o, 125);
    assert!(err(&o).contains("cannot write the daemon's config: "));
    assert_eq!(group.processes(), [""; 0]);
    std::fs::remove_dir(&config).unwrap();

    e.assert_wait(&first, 137, KILLED);
    e.assert_wait(&second, 0, "\nsecond\n");
}

/// It is not known what the processes of the dead daemon have in common.
#[test]
fn a_group_that_may_be_a_job_is_named_with_what_to_do() {
    let e = Env::new("unsure");
    let first = e.submit("test", &format!("{}; sleep 60; true", e.note_group("a")));
    let second = e.submit("test", "echo second");
    let group = e.job_group("a");
    e.wait_for_state(&first, "Running");
    e.crash();
    let jobs = std::fs::read_dir(e.daemon_file("jobs")).unwrap();
    let dirs: Vec<PathBuf> = jobs.map(|d| d.unwrap().path()).collect();
    assert_eq!(dirs.len(), 1);
    let name = dirs[0].file_name().unwrap().to_str().unwrap();
    let mut parts: Vec<_> = name.split('.').collect();
    parts[1] = "unknown";
    std::fs::rename(&dirs[0], dirs[0].with_file_name(parts.join("."))).unwrap();

    let o = e.qrun(&["status"]);
    assert_one_error_line(&o, 125);
    let pgid = &group.0;
    let what = format!("cannot tell whether process group {pgid} is a job of a daemon that died");
    assert!(err(&o).contains(&what), "{}", err(&o));
    let look = format!("look at it with `pgrep -lf -g {pgid}`");
    assert!(err(&o).contains(&look), "{}", err(&o));
    let end = format!("kill -s KILL -- -{pgid}");
    let todo = format!("end it with `{end}`, with sudo if needed");
    assert!(err(&o).contains(&todo), "{}", err(&o));
    assert!(!group.processes().is_empty(), "it was ended unasked");

    // As a user would. The `kill` built into dash, the `sh` of Debian, takes fewer forms than others.
    let s = Command::new("sh").args(["-c", &end]).status().unwrap();
    assert!(s.success());
    e.assert_wait(&second, 0, "\nsecond\n");
    e.assert_wait(&first, 137, KILLED);
}

/// `top` is setuid on macOS, and still belongs to the user who started it. On Linux the system shows
/// such a process like any other.
#[cfg(target_os = "macos")]
#[test]
fn a_setuid_program_that_we_may_end_does_not_hold_up_the_next_daemon() {
    let mode = std::fs::metadata("/usr/bin/top").unwrap().permissions();
    assert_eq!(mode.mode() & 0o4000, 0o4000, "another program is needed");
    // As the first process of the job, and as another one.
    for (name, script) in [
        ("top1", "exec /usr/bin/top -l 0 -s 5 >/dev/null"),
        ("top2", "/usr/bin/top -l 0 -s 5 >/dev/null; true"),
    ] {
        let e = Env::new(name);
        let first = e.submit("test", &format!("{}; {script}", e.note_group("a")));
        let second = e.submit("test", &e.check_alone("a"));
        let group = e.job_group("a");
        let runs = || {
            let commands = group.commands();
            commands.iter().any(|(_, c)| c.contains("top -l 0 -s 5"))
        };
        assert!(within_10s(runs), "top does not run");
        e.wait_for_state(&first, "Running");
        e.crash();
        let o = e.qrun(&["status"]);
        assert_eq!(o.status.code(), Some(0), "{}", err(&o));
        assert_eq!(group.processes(), [""; 0]);
        e.assert_wait(&second, 0, "\nalone\n");
        e.assert_wait(&first, 137, KILLED);
    }
}

/// The number of the job's process group belongs to somebody else by now.
#[test]
fn a_process_of_somebody_else_is_never_ended() {
    use std::os::unix::process::CommandExt;
    let e = Env::new("foreign");
    // Older than the job, so that its start does not give it away.
    let mut other = Command::new("sleep");
    let other = own_files_only(other.arg("60")).process_group(0).spawn();
    let mut other = other.unwrap();
    let other_group = JobGroup(other.id().to_string());
    let first = e.submit("test", &format!("{}; sleep 60; true", e.note_group("a")));
    let second = e.submit("test", "echo second");
    let group = e.job_group("a");
    e.crash();
    let jobs = std::fs::read_dir(e.daemon_file("jobs")).unwrap();
    let dirs: Vec<PathBuf> = jobs.map(|d| d.unwrap().path()).collect();
    assert_eq!(dirs.len(), 1);
    std::fs::rename(dirs[0].join(&group.0), dirs[0].join(&other_group.0)).unwrap();
    drop(group);

    e.assert_wait(&second, 0, "\nsecond\n");
    e.assert_wait(&first, 137, KILLED);
    let ended = other.try_wait().unwrap();
    drop(other_group);
    let _ = other.wait();
    assert_eq!(ended, None);
}

/// `script` starts something that writes a file named `file` and goes on; this waits until the file is there.
fn until_there(file: &Path) -> String {
    format!("until [ -s '{}' ]; do sleep 0.01; done", file.display())
}

impl Env {
    /// The script of a job that leaves two processes in its group, one of which has started another one in a
    /// group of its own. Notes the groups as `NAME` and `NAME-own`, and then ends with `end`.
    fn leaves(&self, name: &str, end: &str) -> String {
        let own = format!("{name}-own");
        let below = in_own_group(&format!("{}; sleep 60", self.note_own_group(&own)));
        format!(
            "{}; sleep 60 & bash -c \"{}\" & {}; echo printed; {end}",
            self.note_group(name),
            below.replace('$', "\\$"),
            until_there(&self.home.join(own)),
        )
    }

    fn assert_gone(&self, name: &str) {
        for name in [name, &format!("{name}-own")] {
            assert_eq!(self.job_group(name).processes(), [""; 0], "{name}");
        }
    }
}

/// No other job waits. They are gone by the time the result is there.
#[test]
fn what_a_finished_job_leaves_is_ended_with_it() {
    let e = Env::new("left");
    for (name, end, code, result) in [
        ("a", "true", 0, " ok (exit 0), "),
        ("b", "exit 3", 3, " failed (exit 3), "),
        ("c", "kill -KILL $(ps -o pgid= -p $$)", 137, KILLED),
    ] {
        let o = e.run(&[], &["bash", "-c", &e.leaves(name, end)]);
        e.assert_gone(name);
        assert_eq!(o.status.code(), Some(code), "{}{}", out(&o), err(&o));
        assert!(out(&o).contains("\nprinted\n"), "{}", out(&o));
        assert!(out(&o).contains(result), "{}", out(&o));
        // Only that it was queued.
        assert!(err(&o).starts_with("qrun: queued task "), "{}", err(&o));
        assert_eq!(err(&o).lines().count(), 1, "{}", err(&o));
    }
    let log = std::fs::read_to_string(e.daemon_file("daemon.log")).unwrap();
    assert!(!log.contains("finished job"), "{log}");
}

/// The second job is queued before the first one ends, and looks for what that has left as the first thing it does.
#[test]
fn the_next_job_starts_once_nothing_is_left_of_the_one_before_it() {
    let e = Env::new("gap");
    let end = e.home.join("end");
    for round in 0..5 {
        let _ = std::fs::remove_file(&end);
        let name = format!("r{round}");
        let first = e.submit("test", &e.leaves(&name, &until_there(&end)));
        let check = [name.clone(), format!("{name}-own")].map(|n| e.check_alone(&n));
        let next = e.submit("test", &check.join("; "));
        let _own = e.job_group(&format!("{name}-own"));
        std::fs::write(&end, "x").unwrap();
        e.assert_wait(&next, 0, "\nalone\nalone\n");
        e.assert_wait(&first, 0, "\nprinted\n");
    }
}

/// The cleanup takes long here: for it the daemon reads the records of its jobs, and one of them is a pipe, which it can
/// read to the end only once this test closes it.
#[test]
fn the_next_job_does_not_start_while_the_one_before_it_is_cleaned_up() {
    let e = Env::new("slow");
    let [end, began] = ["end", "began"].map(|name| e.home.join(name));
    let first = e.submit("test", &e.leaves("a", &until_there(&end)));
    let check = [e.check_alone("a"), e.check_alone("a-own")].join("; ");
    let next = e.submit("test", &format!("echo >'{}'; {check}", began.display()));
    let left = e.job_group("a-own");
    let jobs = std::fs::read_dir(e.daemon_file("jobs")).unwrap();
    let dirs: Vec<PathBuf> = jobs.map(|d| d.unwrap().path()).collect();
    assert_eq!(dirs.len(), 1);
    // Named as the record of a process group.
    let record = dirs[0].join("999999999");
    make_pipe(&record);
    std::fs::write(&end, "x").unwrap();
    let mut pipe = None;
    let reads = within_10s(|| {
        // Fails as long as nobody has opened it to read.
        let mut open = OpenOptions::new();
        let open = open.write(true).custom_flags(libc::O_NONBLOCK);
        pipe = open.open(&record).ok();
        pipe.is_some()
    });
    assert!(reads, "no cleanup");
    // The cleanup after the next job is not to wait for it.
    std::fs::remove_file(&record).unwrap();
    // Long enough for pueue, which looks for jobs to start several times in a second.
    std::thread::sleep(Duration::from_secs(2));
    assert!(!began.exists(), "it has started");
    assert!(!left.processes().is_empty(), "the cleanup is over");
    drop(pipe);
    e.assert_wait(&next, 0, "\nalone\nalone\n");
    e.assert_wait(&first, 0, "\nprinted\n");
}

fn make_pipe(path: &Path) {
    let s = Command::new("mkfifo").arg(path).status().unwrap();
    assert!(s.success());
}

/// The job beside it has something in the background, too, and its own first process waits for nothing.
#[test]
fn the_job_beside_a_finished_one_is_not_touched() {
    let e = Env::new("two");
    e.set_limits("test = 2");
    let script = format!("{}; sleep 60 & sleep 61; true", e.note_group("beside"));
    let id = e.submit("test", &script);
    let beside = e.job_group("beside");
    assert!(within_10s(|| beside.both_sleep()), "the job does not run");
    let before = beside.processes();
    for name in ["a", "b"] {
        let o = e.run(&[], &["bash", "-c", &e.leaves(name, "true")]);
        assert_eq!(o.status.code(), Some(0), "{}{}", out(&o), err(&o));
        e.assert_gone(name);
    }
    assert_eq!(beside.processes(), before);
    assert_eq!(e.task_state(&id).as_deref(), Some("Running"));
    // Its record is still there, so it can be ended with all it has started.
    e.end_job(&id, "cancel");
    assert_eq!(beside.processes(), [""; 0]);
}

/// How `docs/using.md` says that a job leaves something running on purpose, for `sh`.
const DETACH: &str = if cfg!(target_os = "macos") {
    "set -m; CMD &"
} else {
    "setsid -w sh -c 'CMD &'"
};

/// Neither the end of the job, nor the next job, nor the end of a daemon ends it, and nobody waits for it.
#[test]
fn a_job_can_leave_something_running_on_purpose() {
    let page = concat!(env!("CARGO_MANIFEST_DIR"), "/docs/using.md");
    let page = std::fs::read_to_string(page).unwrap();
    assert!(page.contains(DETACH), "docs/using.md does not say {DETACH}");
    let e = Env::new("onpurpose");
    let mut detached = vec![];
    // Alone, and as a part of a script.
    for (i, end) in ["", "\necho end"].iter().enumerate() {
        let name = format!("d{i}");
        let file = e.home.join(&name);
        let script = e.home.join(format!("{name}.sh"));
        std::fs::write(
            &script,
            format!(
                "echo $(ps -o pgid= -p $$) >'{}'\nexec sleep 60",
                file.display()
            ),
        )
        .unwrap();
        let command = format!("sh {} >/dev/null 2>&1", script.display());
        let o = e.run(&[], &["sh", "-c", &(DETACH.replace("CMD", &command) + end)]);
        assert_eq!(o.status.code(), Some(0), "{}{}", out(&o), err(&o));
        let group = e.job_group(&name);
        assert_eq!(group.processes().len(), 1, "{name}");
        detached.push(group);
    }
    let live = || detached.iter().all(|g| g.processes().len() == 1);
    for how in ["-KILL", "-TERM"] {
        let running = e.submit("test", &format!("{}; sleep 60", e.note_group("a")));
        let next = e.submit("test", "echo next");
        // Until the daemon has ended: one that sees the job end before that starts the next one.
        let _group = e.job_group("a");
        e.end_job(&running, how);
        e.assert_wait(&next, 0, "\nnext\n");
        e.assert_wait(&running, 137, KILLED);
        std::fs::remove_file(e.home.join("a")).unwrap();
        assert!(live(), "{how}");
    }
}

/// The daemon has died before it could end what is left. An older qrun never did it, and has left the records of
/// jobs that ended long ago.
#[test]
fn what_a_finished_job_left_behind_does_not_hold_up_the_next_daemon() {
    let e = Env::new("behind");
    // This daemon does not end a group that is not the job's own, so it can stand for what an older one has left.
    let script = format!(
        "set -m; ({}; sleep 60) >/dev/null 2>&1 & {}; echo done",
        e.note_own_group("a"),
        until_there(&e.home.join("a"))
    );
    let o = e.run(&[], &["bash", "-c", &script]);
    assert_eq!(o.status.code(), Some(0), "{}{}", out(&o), err(&o));
    let left = e.job_group("a");
    assert!(!left.processes().is_empty());
    let running = e.submit("test", &format!("{}; sleep 60; true", e.note_group("b")));
    let group = e.job_group("b");
    let queued = e.submit("test", &e.check_alone("a"));
    let jobs = std::fs::read_dir(e.daemon_file("jobs")).unwrap();
    let dirs: Vec<PathBuf> = jobs.map(|d| d.unwrap().path()).collect();
    assert_eq!(dirs.len(), 1);
    // What `shell_command` writes. Only on Linux there is something in the first line.
    let stat = std::fs::read_to_string(format!("/proc/{}/stat", left.0)).unwrap_or("\n".into());
    std::fs::write(dirs[0].join(&left.0), format!("{stat}0 other")).unwrap();
    // Older than the queue file, as the record of a job that ended long ago.
    let record = File::options().write(true).open(dirs[0].join(&left.0));
    let queue = std::fs::metadata(e.daemon_file("state.json")).unwrap();
    let before = queue.modified().unwrap() - Duration::from_millis(1);
    record.unwrap().set_modified(before).unwrap();
    e.crash();

    e.assert_wait(&queued, 0, "\nalone\n");
    e.assert_wait(&running, 137, KILLED);
    assert_eq!(group.processes(), [""; 0]);
    assert_eq!(left.processes(), [""; 0]);
}
/// How a job is started must not show in the job. The reference is what pueue does by itself.
#[test]
fn a_job_does_not_notice_that_it_is_recorded() {
    let e = Env::new("same");
    let line = "echo \"$0 $#\"; ps -o command= -p $$; ls /dev/fd | wc -l; env -0 >env";
    let envs = || {
        let odd = [("stat", "a"), ("s", "b"), ("QRUN_ODD", "{{ x }} 'y'\nz")];
        own_variables().chain(odd.map(|(k, v)| (k.to_string(), v.to_string())))
    };
    assert_eq!(e.qrun(&["status"]).status.code(), Some(0));
    // Not in the output, because a failed test prints that, and anybody can read the log of the CI.
    let variables = || -> BTreeSet<(String, String)> {
        let text = std::fs::read_to_string(e.home.join("env")).unwrap();
        let split = |v: &str| {
            let (name, value) = v.split_once('=').unwrap_or(("", v));
            (name.to_string(), value.to_string())
        };
        text.split_terminator('\0').map(split).collect()
    };
    e.ask_daemon(Request::Add(AddRequest {
        command: line.into(),
        path: e.home.clone(),
        envs: envs().collect(),
        group: "default".into(),
        ..AddRequest::default()
    }));
    let o = e.qrun(&["wait", "1000000000"]);
    assert_eq!(o.status.code(), Some(0), "{}{}", out(&o), err(&o));
    let job = std::fs::read_to_string(log_path(&o)).unwrap();
    let job_variables = variables();
    let odd = ("QRUN_ODD".to_string(), "{{ x }} 'y'\nz".to_string());
    assert!(job_variables.contains(&odd), "QRUN_ODD is not as given");
    let mut plain = Command::new("/bin/sh");
    plain
        .args(["-c", line])
        .current_dir(&e.home)
        .env_clear()
        .envs(envs())
        .env("PUEUE_GROUP", "default")
        .env("PUEUE_WORKER_ID", "0")
        .stdin(Stdio::piped())
        .stderr(Stdio::null());
    // Whoever started the tests may have left files open. The daemon does not have them, so this shell
    // must not get them either.
    own_files_only(&mut plain);
    let plain = plain.output().unwrap();
    assert_eq!(job, out(&plain));
    let plain_variables = variables();
    let differ = job_variables.symmetric_difference(&plain_variables);
    let names: BTreeSet<&String> = differ.map(|(name, _)| name).collect();
    assert!(names.is_empty(), "variables that differ: {names:?}");
}

/// The input of a job is empty, whatever that of the `run` is. One without data is not worth a word.
#[test]
fn a_job_that_reads_its_input_ends_at_once() {
    let e = Env::new("input");
    let empty = e.home.join("empty");
    std::fs::write(&empty, "").unwrap();
    let file = std::fs::File::open(&empty).unwrap();
    // Nobody writes to the pipe, and it stays open until the `run` has ended.
    for input in [Stdio::null(), file.into(), Stdio::piped()] {
        let mut c = e.command();
        c.args(["run", "-g", "test", "--", "cat"]).stdin(input);
        let o = Background::start(c).output_within_10s();
        assert_eq!(o.status.code(), Some(0), "{}{}", out(&o), err(&o));
        assert!(out(&o).starts_with("qrun: no output\n"), "{}", out(&o));
        assert!(!err(&o).contains("input"), "{}", err(&o));
    }
}

const INPUT_REFUSED: &str = "qrun: not queued: a job gets no input, but this command was given some: put a script into \
                             a file and run that, or add </dev/null if the input is not for the job\n";

/// It would never run, and the job would end with exit 0 all the same.
#[test]
fn a_script_on_standard_input_is_refused() {
    let e = Env::new("script");
    let script = e.home.join("script");
    std::fs::write(&script, "exit 1\n").unwrap();
    let script = script.display();
    let refused = |mut c: Command, what: &str| {
        c.args(["-g", "test", "--", "bash", "-s"]);
        let o = Background::start(c).output();
        assert_eq!(o.status.code(), Some(125), "{what}: {}{}", out(&o), err(&o));
        assert_eq!((out(&o), err(&o)), (String::new(), INPUT_REFUSED.into()));
    };
    for command in ["run", "submit"] {
        // A here-document is a file for one shell and a pipe for another.
        for shell in ["sh", "bash"] {
            for way in ["<<'E'\nexit 1\nE\n".to_string(), format!("<'{script}'")] {
                let mut c = Command::new(shell);
                c.envs(e.command().get_envs().filter_map(|(k, v)| Some((k, v?))));
                c.args(["-c", &format!("\"$@\" {way}"), "sh", QRUN, command]);
                refused(c, &way);
            }
        }
        // What `cat script | qrun run ...` leaves once `cat` has ended. perl makes the pipe, because a child that
        // another test starts could hold on to the writer of one that is made here.
        let pipe = "pipe R, W; syswrite W, qq(exit 1\\n); close W; open STDIN, '<&R'; exec @ARGV";
        let mut c = Command::new("perl");
        c.envs(e.command().get_envs().filter_map(|(k, v)| Some((k, v?))));
        c.args(["-e", pipe, "--", QRUN, command]);
        refused(c, "a pipe");
    }
    // It is refused before the lock is taken and before a daemon is started.
    assert!(!e.home.join("daemon").exists());
    assert!(!e.home.join("lock").exists());
}

/// The same line for a command that would attach, and qrun takes nothing from what it refuses.
#[test]
fn a_refused_input_is_left_as_it_was() {
    let e = Env::new("left");
    let id = e.submit("test", "sleep 60");
    let text = e.home.join("text");
    std::fs::write(&text, "one\ntwo\n").unwrap();
    let script = format!(
        "{{ read -r line; {QRUN} submit -g test -- sh -c 'sleep 60'; echo \"$? $line\"; cat; }} <'{}'",
        text.display()
    );
    let mut c = Command::new("bash");
    c.envs(e.command().get_envs().filter_map(|(k, v)| Some((k, v?))));
    let o = c.args(["-c", &script]).output_in_time();
    assert_eq!(
        (out(&o), err(&o)),
        ("125 one\ntwo\n".into(), INPUT_REFUSED.into())
    );
    e.qrun(&["cancel", &id]);
}

/// Some harnesses keep one shell and write each command to its input, and behind it a line that prints a mark.
/// That line waits in the input of the command.
#[test]
fn a_shell_that_is_fed_through_a_pipe_can_queue() {
    let e = Env::new("fed");
    let mut c = Command::new("bash");
    c.envs(e.command().get_envs().filter_map(|(k, v)| Some((k, v?))));
    own_files_only(&mut c);
    c.stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut shell = c.spawn().unwrap();
    let mut input = shell.stdin.take().unwrap();
    let done = e.home.join("done");
    let lines = format!(
        "{QRUN} run -g test -- sh -c 'cat; exit 3'\necho \"mark $?\"\n{QRUN} run -g test -- true </dev/null; : >'{}'\n",
        done.display()
    );
    input.write_all(lines.as_bytes()).unwrap();
    // The writer stays there until both have ended.
    let ended = (0..COMMAND_LIMIT.as_secs() * 10).any(|_| {
        std::thread::sleep(Duration::from_millis(100));
        done.exists()
    });
    drop(input);
    let o = ended_in_time(shell, "a shell that is fed");
    assert!(ended, "{}{}", out(&o), err(&o));
    assert!(out(&o).contains("\nmark 3\n"), "{}{}", out(&o), err(&o));
    let note = "qrun: queued task 0 in group test\nqrun: the job does not get the input that waits here: a script goes \
                into a file; </dev/null if it is not for the job\n";
    assert!(err(&o).starts_with(note), "{}", err(&o));
    assert_eq!(err(&o).matches("input").count(), 1, "{}", err(&o));
}

/// One call of such a harness can have a long text behind the command, and all of it is written at once. The pipe is then
/// as full as that of `cat big | qrun run -- bash -s`, so a full one is no reason to refuse.
#[test]
fn a_shell_that_is_fed_more_than_a_pipe_holds_can_queue() {
    let e = Env::new("fedlong");
    let mut c = Command::new("bash");
    c.envs(e.command().get_envs().filter_map(|(k, v)| Some((k, v?))));
    own_files_only(&mut c);
    c.stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut shell = c.current_dir(&e.home).spawn().unwrap();
    let mut input = shell.stdin.take().unwrap();
    let text = "a line of a file\n".repeat(20_000);
    let queue =
        |command| format!("{QRUN} {command} -g test -- sh -c 'cat; exit 3'\necho \"mark $?\"\n");
    let lines = format!(
        "{}{}cat >text <<'E'\n{text}E\n",
        queue("submit"),
        queue("run")
    );
    // It waits until the shell has read most of it. If the shell ends early, that is an error here, and shows below.
    let writer = std::thread::spawn(move || {
        let _ = input.write_all(lines.as_bytes());
    });
    let o = ended_in_time(shell, "a shell that is fed");
    writer.join().unwrap();
    let printed = format!("{}{}", out(&o), err(&o));
    assert!(out(&o).starts_with("0\nmark 0\n"), "{printed}");
    assert!(out(&o).ends_with("\nmark 3\n"), "{printed}");
    let note = "\nqrun: the job does not get the input that waits here: ";
    assert_eq!(err(&o).matches(note).count(), 2, "{printed}");
    // qrun has taken nothing of it.
    let written = std::fs::read_to_string(e.home.join("text")).unwrap();
    assert!(written == text, "{} bytes", written.len());
}

/// ripgrep without a path does this: it searches its input if that is a pipe, and else the directory.
#[test]
fn a_job_that_reads_its_input_only_from_a_pipe_does_not_read_it() {
    let e = Env::new("pipe");
    let script = "if [ -p /dev/stdin ]; then cat; echo input; else echo directory; fi";
    let mut c = e.command();
    c.args(["run", "-g", "test", "--", "sh", "-c", script]);
    let o = Background::start(c).output_within_10s();
    assert_eq!(o.status.code(), Some(0), "{}{}", out(&o), err(&o));
    assert!(out(&o).contains("\ndirectory\n"), "{}", out(&o));
}

/// The empty input shows neither in the command nor in the exit code, and dedupe still works.
#[test]
fn a_job_that_reads_its_input_is_reported_as_it_was_given() {
    let e = Env::new("given");
    let script = "cat; echo read; while [ ! -e go ]; do sleep 0.1; done; exit 7";
    let given = format!("sh -c '{script}'");
    let submit = || {
        let mut c = e.command();
        c.args(["submit", "-g", "test", "--", "sh", "-c", script]);
        c.current_dir(&e.home).output_in_time()
    };
    let first = submit();
    let id = out(&first).trim().to_string();
    let so_far = || out(&e.qrun(&["log", "--print", &id]));
    assert!(within_10s(|| so_far() == "read\n"), "{}", so_far());

    let status = e.qrun(&["status", "--json"]);
    let status: Value = serde_json::from_slice(&status.stdout).unwrap();
    assert_eq!(status[0]["command"], *given);
    let second = submit();
    assert_eq!(out(&second), out(&first));
    assert!(
        err(&second).contains("attached to task"),
        "{}",
        err(&second)
    );

    std::fs::write(e.home.join("go"), "").unwrap();
    let o = e.wait_beside(&id).output_within_10s();
    assert_eq!(o.status.code(), Some(7), "{}{}", out(&o), err(&o));
    assert_eq!(e.results(&id)[0]["command"], *given);
}

/// Jobs that cannot be recorded do not run, and say what to do about it.
#[test]
fn a_job_does_not_run_when_the_records_were_deleted() {
    let e = Env::new("norec");
    assert_eq!(e.qrun(&["status"]).status.code(), Some(0));
    std::fs::remove_dir_all(e.daemon_file("jobs")).unwrap();
    let o = e.run(&[], &["echo", "it ran"]);
    let id = e.submit("test", "echo it ran");
    e.wait_for_state(&id, "Done");
    let log = e.qrun(&["log", &id]);
    assert_one_error_line(&log, 125);
    assert_eq!(err(&log), format!("qrun: no log for task {id}\n"));
    let waits = [(); 2].map(|()| e.qrun(&["wait", &id]));
    let pid_file = e.daemon_file("pueue.pid");
    let advice = format!(
        "; if that directory was deleted, wait until no job runs and stop the daemon with kill (its process \
         id is in {}; if it was started in another container, the number counts only there); the next command starts \
         a new one",
        pid_file.display()
    );
    for (o, id) in [(&o, "0"), (&waits[0], &*id), (&waits[1], &*id)] {
        assert_eq!(o.status.code(), Some(125), "{}{}", out(o), err(o));
        let text = out(o);
        let report = text.strip_prefix("qrun: saved result of task ");
        let report = report.map_or(&*text, |t| t.split_once('\n').unwrap().1);
        let [why, result] = report.lines().collect::<Vec<_>>()[..] else {
            panic!("{text}");
        };
        let start = format!("qrun: task {id} did not run, because it cannot be recorded in ");
        let reason = why
            .strip_prefix(&start)
            .and_then(|w| w.strip_suffix(&advice));
        let (place, error) = reason.expect(why).split_once(" (sh: ").expect(why);
        // Each shell has its own words for it.
        let known = ["No such file or directory)", "nonexistent)"];
        assert!(known.iter().any(|k| error.ends_with(k)), "{why}");
        assert!(error.contains(place), "{why}");
        let start = format!("qrun: task {id} not started (exit 125), waited ");
        assert!(result.starts_with(&start), "{result}");
        assert!(result.ends_with(", ran 0s, no log"), "{result}");
        let saved = &e.results(id)[0];
        assert_eq!(saved["result"], "not started");
        assert_eq!(saved["log"], Value::Null);
    }
    // A job that ends with 125 itself has run.
    e.stop_daemon();
    let o = e.run(&[], &["sh", "-c", "echo it ran; exit 125"]);
    assert_eq!(o.status.code(), Some(125));
    assert!(out(&o).contains(" failed (exit 125), "), "{}", out(&o));
    let o = e.run(&[], &["echo", "it ran"]);
    assert_eq!(o.status.code(), Some(0), "{}{}", out(&o), err(&o));
}

/// `daemon/` was deleted under a daemon, so a second one could start. When the first one ends it
/// takes nothing away from the second. That one has to be ended by hand once its socket is gone.
#[test]
fn the_daemon_to_end_by_hand_is_named() {
    let e = Env::new("name");
    let by_hand = || {
        let mut c = e.command();
        c.arg("daemon");
        let daemon = Background::start(c);
        assert!(within_10s(|| e.daemon_file("socket").exists()));
        assert!(within_10s(|| e.daemon_pid().is_some()));
        daemon
    };
    let first = by_hand();
    let first_pid = e.daemon_pid().unwrap();
    std::fs::remove_dir_all(e.home.join("daemon")).unwrap();
    let second = by_hand();
    let pid = e.daemon_pid().unwrap();
    assert_ne!(pid, first_pid);
    signal(&first_pid, "-TERM");
    first.output();
    assert!(e.daemon_file("socket").exists());
    std::fs::remove_file(e.daemon_file("socket")).unwrap();

    let status = e.qrun(&["status"]);
    let daemon = e.qrun(&["daemon"]);
    signal(&pid, "-TERM");
    second.output();
    assert_names_the_lost_daemon(&status, &pid);
    assert_one_error_line(&daemon, 125);
    assert_eq!(err(&daemon), another_daemon(&e));
    // Ended as the lines say, it is in nobody's way.
    assert_eq!(e.qrun(&["status"]).status.code(), Some(0));
}

/// Two jobs are queued in a group when the daemon stops, and the limit is lowered from 2 to 1 before
/// it starts again. Whichever command starts it, the two run one after the other.
#[test]
fn every_command_sets_the_limit_before_queued_jobs_go_on() {
    let cases: [(&str, &str, &[&str]); 6] = [
        ("status", "test = 1", &["status"]),
        ("wait", "test = 1", &["wait", "0"]),
        ("log", "test = 1", &["log", "0"]),
        ("cancel", "test = 1", &["cancel", "4"]),
        ("run", "test = 1", &["run", "-g", "other", "--", "true"]),
        // Nobody knows the limit now.
        ("bad", "test = ", &["status"]),
    ];
    for (name, limits, command) in cases {
        let e = Env::new(&format!("lower-{name}"));
        e.set_limits("test = 2");
        // `mkdir` fails if the other job is between its `mkdir` and its `rmdir`.
        let busy = e.home.join("busy");
        let job = format!("mkdir {0} && sleep 0.5 && rmdir {0}", busy.display());
        for script in ["sleep 60", "sleep 61", &job, &format!("{job} "), "true"] {
            e.submit("test", script);
        }
        let running = |id| e.task_state(id).as_deref() == Some("Running");
        assert!(within_10s(|| running("0") && running("1")), "two jobs run");
        e.stop_daemon();
        e.set_limits(limits);
        let o = e.qrun(command);
        let code = if name == "wait" { 137 } else { 0 };
        assert_eq!(o.status.code(), Some(code), "{name}: {}", err(&o));
        assert_eq!(e.limit("test"), 1, "{name}");
        for id in ["2", "3"] {
            e.assert_wait(id, 0, " ok ");
        }
    }
}

/// The path at the end of a report.
fn log_path(o: &Output) -> PathBuf {
    PathBuf::from(out(o).rsplit(", log ").next().unwrap().trim_end())
}

#[test]
fn output_is_saved_byte_for_byte() {
    let e = Env::new("bytes");
    let script =
        r"printf 'a\377\000\200b\r\n'; while [ ! -e go ]; do sleep 0.1; done; printf '\376end' >&2";
    let start = b"a\xff\x00\x80b\r\n";
    let o = e
        .command()
        .args(["submit", "--", "sh", "-c", script])
        .current_dir(&e.home)
        .output_in_time();
    let id = out(&o).trim().to_string();
    // `log` on a running job gives what it has printed so far.
    let so_far = || {
        let o = e.qrun(&["log", &id]);
        assert_eq!(o.status.code(), Some(0), "{}", err(&o));
        std::fs::read(out(&o).trim_end()).unwrap()
    };
    assert!(within_10s(|| !so_far().is_empty()));
    assert_eq!(so_far(), start);
    assert_eq!(e.qrun(&["log", "--print", &id]).stdout, start);
    std::fs::write(e.home.join("go"), "").unwrap();

    let o = e.qrun(&["wait", &id]);
    assert_eq!(o.status.code(), Some(0), "{}", err(&o));
    let all = [&start[..], b"\xfeend"].concat();
    assert_eq!(std::fs::read(log_path(&o)).unwrap(), all);
    let printed = e.qrun(&["log", "--print", &id]).stdout;
    let line = printed.iter().position(|b| *b == b'\n').unwrap() + 1;
    assert!(printed.starts_with(b"qrun: saved result of task "));
    assert_eq!(printed[line..], all);
}

/// A job has its log file as output, and on Linux `/dev/stderr` opens that file again. If the Linux half
/// fails because nothing is lost any more, "A job that empties its own log" in `docs/features/log.md` is out
/// of date.
#[test]
fn only_linux_lets_a_job_empty_its_own_log() {
    let e = Env::new("reopen");
    let numbers: String = (1..=1000).map(|n| format!("{n}\n")).collect();
    let saved = |write: &str| {
        let script = format!("seq 1000; echo oops {write}; echo last; exit 3");
        let o = e.run(&[], &["sh", "-c", &script]);
        assert_eq!(o.status.code(), Some(3), "{write}: {}", err(&o));
        (std::fs::read_to_string(log_path(&o)).unwrap(), out(&o))
    };
    assert_eq!(saved(">&2").0, format!("{numbers}oops\nlast\n"));
    for (write, message) in [
        ("> /dev/stderr", "oops\n"),
        ("> /dev/stdout", "oops\n"),
        ("| tee /dev/stderr", "oops\noops\n"),
    ] {
        let (log, printed) = saved(write);
        if cfg!(target_os = "linux") {
            assert_eq!(log.replace('\0', ""), format!("{message}last\n"), "{write}");
            let nuls = log.matches('\0').count();
            let text = printed.split_once('\n').unwrap().1;
            let start = format!(
                "qrun: {nuls} NUL bytes left out; if the job wrote to /dev/stderr or /dev/stdout with > or \
                 tee, the output before that is lost (>&2 is safe)\n{message}last\nqrun: task "
            );
            assert!(text.starts_with(&start), "{write}: {text:?}");
        } else {
            assert_eq!(log, format!("{numbers}{message}last\n"), "{write}");
        }
    }
}

/// What `docs/features/log.md` says about `>>`, about a long message, and about one that comes last.
#[test]
fn only_linux_lets_a_message_take_the_place_of_other_output() {
    let e = Env::new("reopen2");
    let numbers: String = (1..=1000).map(|n| format!("{n}\n")).collect();
    let long = "a-much-longer-line-than-that";
    for (script, linux, macos) in [
        (
            "seq 1000; echo oops >> /dev/stderr; echo last".to_string(),
            format!("{numbers}last\n"),
            format!("{numbers}oops\nlast\n"),
        ),
        (
            format!("seq 2; echo {long} > /dev/stderr; echo last"),
            "a-mulast\nnger-line-than-that\n".into(),
            format!("1\n2\n{long}\nlast\n"),
        ),
        (
            "seq 1000; echo oops > /dev/stderr".into(),
            "oops\n".into(),
            format!("{numbers}oops\n"),
        ),
    ] {
        let o = e.run(&[], &["sh", "-c", &script]);
        let log = std::fs::read_to_string(log_path(&o)).unwrap();
        let expected = if cfg!(target_os = "linux") {
            linux
        } else {
            macos
        };
        assert_eq!(log, expected, "{script}");
        assert!(!out(&o).contains("NUL"), "{script}: {}", out(&o));
    }
}

/// The report of a finished task without its result line, and the path of the log.
fn report(o: &Output) -> (String, String) {
    assert_eq!(err(o).lines().filter(|l| !l.contains(" task ")).count(), 0);
    let (text, log) = (out(o), log_path(o).to_str().unwrap().to_string());
    let result = text.trim_end().rfind('\n').unwrap() + 1;
    assert!(text[result..].starts_with("qrun: task "), "{text}");
    (text[..result].into(), log)
}

impl Env {
    /// What `run`, the `wait` that collects a task, and a `wait` for a saved result print for a job,
    /// without the result line and the line that says which task it was. With the path of each log.
    fn reports(&self, script: &str) -> Vec<(String, String)> {
        let run = self.run(&[], &["sh", "-c", script]);
        let id = self.submit("test", script);
        let wait = self.qrun(&["wait", &id]);
        let (saved, log) = report(&self.qrun(&["wait", &id]));
        let (first, saved) = saved.split_once('\n').unwrap();
        assert!(first.starts_with("qrun: saved result of task "), "{first}");
        vec![report(&run), report(&wait), (saved.into(), log)]
    }
}

#[test]
fn a_long_line_is_cut_and_the_log_keeps_it() {
    let e = Env::new("long");
    let script = "echo a; head -c 2000000 /dev/zero | tr '\\0' x";
    let half = "x".repeat(250);
    for (text, log) in e.reports(script) {
        let header = "qrun: 2 lines, long lines cut";
        let cut = format!("{header}\na\n{half} [1999500 more characters] {half}\n");
        assert!(text == cut, "{} bytes", text.len());
        let all = "a\n".to_string() + &"x".repeat(2_000_000);
        assert!(std::fs::read(&log).unwrap() == all.as_bytes());
        let id = log.rsplit_once('-').unwrap().1.trim_end_matches(".log");
        let printed = out(&e.qrun(&["log", "--print", id]));
        assert!(printed.split_once('\n').unwrap().1 == all);
    }
}

#[test]
fn a_cut_line_shows_the_error_at_its_end() {
    let e = Env::new("cutend");
    let script = r#"print "." x 3000, " error: E0425\n"; exit 15"#;
    let o = e.run(&[], &["perl", "-e", script]);
    assert_eq!(o.status.code(), Some(15));
    let (start, end) = (".".repeat(250), ".".repeat(237));
    let line = format!("\n{start} [2513 more characters] {end} error: E0425\n");
    assert!(out(&o).contains(&line), "{}", out(&o));
}

#[test]
fn a_cut_line_does_not_colour_what_comes_after_it() {
    let e = Env::new("cutcolour");
    let script = r#"print "\e[1;31mred", "." x 3000, "\e[4mend\nnext\n""#;
    let o = e.run(&[], &["perl", "-e", script]);
    let text = out(&o);
    assert!(!text.contains('\u{1b}'), "{text:?}");
    let rest = text.split_once("more characters] ").unwrap().1;
    let mut lines = rest.lines();
    assert!(lines.next().unwrap().ends_with("..end"), "{rest}");
    assert_eq!(lines.next(), Some("next"));
    assert!(lines.next().unwrap().starts_with("qrun: task "), "{rest}");
}

#[test]
fn a_cut_line_does_not_leave_a_colour_on() {
    let e = Env::new("cutreset");
    let script = r#"print "\e[31mred\n", "z" x 600, "\e[0m\x0e\xc2\x9b32m\nplain\n""#;
    let o = e.run(&[], &["perl", "-e", script]);
    let half = "z".repeat(250);
    let cut = format!("{half} [100 more characters] {half}\u{1b}(B\u{f}\u{1b}[0m");
    let start = format!("\u{1b}[31mred\n{cut}\nplain\nqrun: task ");
    let (_, text) = out(&o)
        .split_once('\n')
        .map(|(a, b)| (a.to_string(), b.to_string()))
        .unwrap();
    assert!(text.starts_with(&start), "{text:?}");
}

#[test]
fn of_an_overwritten_line_only_the_last_text_is_printed() {
    let e = Env::new("over");
    let script = r"printf '10%%\r50%%\r100%%\ndone\r\n\r1/2\r2/2'";
    for (text, log) in e.reports(script) {
        assert_eq!(text, "qrun: 3 lines\n100%\ndone\n2/2\n");
        let all = b"10%\r50%\r100%\ndone\r\n\r1/2\r2/2";
        assert_eq!(std::fs::read(log).unwrap(), all);
    }
}

#[test]
fn a_colour_code_after_a_carriage_return_hides_no_text() {
    let e = Env::new("crcode");
    let script = r"printf 'FAILED x\r\033[0m\n50%%\r100%%\r\033[0m\nerror\r\033[K\n'";
    for (text, _) in e.reports(script) {
        assert_eq!(
            text,
            "qrun: 3 lines\nFAILED x\u{1b}[0m\n100%\u{1b}[0m\n\u{1b}[K\n"
        );
    }
}

#[test]
fn ordinary_output_is_printed_as_it_is() {
    let e = Env::new("plain");
    let line = |i: usize| format!("{i} \t\u{1b}[1mé€😀\u{1b}[0m{}\n", "x".repeat(3 * i));
    let text: String = (1..=60).map(line).collect();
    std::fs::write(e.home.join("text"), &text).unwrap();
    let script = format!("cat {}", e.home.join("text").display());
    for (printed, _) in e.reports(&script) {
        assert_eq!(printed, format!("qrun: 60 lines\n{text}"));
    }
}

/// Claude Code shows an agent only the start of an output of more than 30,000 characters. Its docs do
/// not say what it counts, so this holds for UTF-16 units, of which there are never fewer.
#[test]
fn a_report_has_at_most_25000_characters_by_default() {
    let e = Env::new("whole");
    // The second is two units.
    for c in ["é", "😀"] {
        a_report_of_long_lines_has_at_most_25000_characters(&e, c);
    }
}

fn a_report_of_long_lines_has_at_most_25000_characters(e: &Env, c: &str) {
    let line = |i: usize| format!("{i:02}{}{i:02}\n", c.repeat(596));
    let text: String = (1..=60).map(line).collect();
    std::fs::write(e.home.join("text"), &text).unwrap();
    let cat = format!("cat {}", e.home.join("text").display());

    let half = c.repeat(248);
    let cut = |i: usize| format!("{i:02}{half} [100 more characters] {half}{i:02}\n");
    let id = e.submit("test", &cat);
    let waits = [["wait", &id], ["wait", &id]].map(|a| e.qrun(&a));
    for o in [e.run(&[], &["sh", "-c", &cat])].iter().chain(&waits) {
        let size = out(o).encode_utf16().count();
        assert!((23_500..=25_000).contains(&size), "{size}");
        let (text, _) = report(o);
        let text = &text[text.find("qrun: last ").unwrap()..];
        let (header, lines) = text.split_once('\n').unwrap();
        let shown = lines.lines().count();
        assert_eq!(header, format!("qrun: last {shown} of 60 lines"));
        assert_eq!(lines, (61 - shown..=60).map(cut).collect::<String>());
    }

    // Who names a number of lines gets them.
    for args in [
        &["wait", "--tail", "60", &id] as &[&str],
        &["wait", &id, "--tail", "99"],
    ] {
        let (text, _) = report(&e.qrun(args));
        let header = String::from("qrun: 60 lines, long lines cut\n");
        assert!(text.ends_with(&(header + &(1..=60).map(cut).collect::<String>())));
    }
}

/// The most memory that qrun had, in bytes. Its output is thrown away. On Linux this is never less than what the
/// calling process holds, because a process keeps that number when it becomes another program.
fn memory(c: &mut Command) -> i64 {
    let child = c.stdout(Stdio::null()).stderr(Stdio::null()).spawn();
    let pid = child.unwrap().id() as libc::pid_t;
    let mut status = 0;
    // SAFETY: a struct of numbers.
    let mut used: libc::rusage = unsafe { std::mem::zeroed() };
    // SAFETY: both pointers are valid, and nothing else waits for this child.
    let ended = unsafe { libc::wait4(pid, &mut status, 0, &mut used) };
    assert_eq!((ended, status), (pid, 0));
    let unit = if cfg!(target_os = "macos") { 1 } else { 1024 };
    used.ru_maxrss * unit
}

#[test]
fn a_log_is_never_held_in_memory() {
    const CHILD: &str = "QRUN_TEST_MEMORY";
    const SIZE: i64 = 40_000_000;
    // This test again, in a process of its own: here the other tests hold memory too, and `memory` would count it.
    if std::env::var_os(CHILD).is_none() {
        let mut c = Command::new(std::env::current_exe().unwrap());
        c.args(["--exact", "--nocapture", "a_log_is_never_held_in_memory"]);
        let o = own_files_only(c.env(CHILD, "1")).output().unwrap();
        assert!(o.status.success(), "{}{}", out(&o), err(&o));
        assert!(out(&o).contains("1 passed"), "{}", out(&o));
        return;
    }
    let e = Env::new("memory");
    // One long line, and many lines that are all asked for.
    let lines = format!("yes {} | head -n 400000", "x".repeat(99));
    for script in ["head -c 40000000 /dev/zero", &lines] {
        let id = e.submit("test", script);
        let run = [
            "run", "-g", "test", "--tail", "99999999", "--", "sh", "-c", script,
        ];
        for args in [
            &["wait", "--tail", "99999999", &id] as &[&str],
            &["wait", &id],
            &["log", "--print", &id],
            &run,
        ] {
            let used = memory(e.command().args(args));
            assert!(used < SIZE / 2, "{args:?} had {used} bytes");
        }
    }
}

/// The log of a running job is a snapshot, also if the job ends and is collected while it is read.
#[test]
fn a_log_that_is_read_does_not_change() {
    let e = Env::new("reread");
    let go = e.home.join("go");
    let script = format!(
        "head -c 1000000 /dev/zero; while [ ! -e {} ]; do sleep 0.1; done; echo more",
        go.display()
    );
    let id = e.submit("test", &script);
    let size = || {
        let path = out(&e.qrun(&["log", &id]));
        std::fs::metadata(path.trim_end()).unwrap().len()
    };
    assert!(within_10s(|| size() == 1_000_000));
    let mut print = e.command();
    print.args(["log", "--print", &id]).stdout(Stdio::piped());
    let mut child = print.spawn().unwrap();
    let mut from = child.stdout.take().unwrap();
    let mut read = vec![0];
    // It has begun, and it cannot end: a pipe holds much less.
    from.read_exact(&mut read).unwrap();

    std::fs::write(go, "").unwrap();
    assert_eq!(e.qrun(&["wait", &id]).status.code(), Some(0));
    from.read_to_end(&mut read).unwrap();
    assert_eq!(child.wait().unwrap().code(), Some(0));
    assert_eq!(read.len(), 1_000_000);
    assert_eq!(size(), 1_000_005);
}

#[test]
fn a_log_that_cannot_be_read_is_one_line_and_keeps_the_exit_code() {
    let e = Env::new("noread");
    let id = e.submit("test", "echo hi; exit 7");
    let log = log_path(&e.qrun(&["wait", &id]));
    // Also for root, who may read every file.
    std::fs::remove_file(&log).unwrap();
    std::fs::create_dir(&log).unwrap();
    let o = e.qrun(&["wait", &id]);
    assert_eq!(o.status.code(), Some(7));
    let reason = format!("qrun: cannot read {}: ", log.display());
    assert!(err(&o).starts_with(&reason), "{}", err(&o));
    assert_eq!(err(&o).lines().count(), 1);
    let lines = out(&o);
    assert_eq!(lines.lines().count(), 2, "{lines}");
    assert!(lines.contains("failed (exit 7)"), "{lines}");
}

/// A queued job has printed nothing yet, which is not an error.
#[test]
fn log_of_a_queued_job_is_empty() {
    let e = Env::new("qlog");
    let running = e.submit("test", "sleep 60");
    let queued = e.submit("test", "echo hi");
    let o = e.qrun(&["log", "--print", &queued]);
    assert_eq!(o.status.code(), Some(0), "{}", err(&o));
    assert_eq!(out(&o), "");
    for id in [queued, running] {
        let o = e.qrun(&["cancel", &id]);
        assert_eq!(out(&o), format!("qrun: cancelled task {id}\n"));
        assert_eq!(o.status.code(), Some(0), "{}", err(&o));
    }
    assert_eq!(e.state()["tasks"], serde_json::json!({}));
}

/// What `log` says about a running job.
fn still_running(id: &str) -> String {
    format!("qrun: task {id} is still running; this is a copy of its output so far\n")
}

/// The copy never grows, so whoever looks at it twice would take the job for hung.
#[test]
fn log_says_that_a_job_has_not_ended() {
    let e = Env::new("notended");
    let go = e.home.join("go");
    let script = format!(
        "echo one; until [ -e {} ]; do sleep 0.1; done",
        go.display()
    );
    let running = e.submit("test", &script);
    let queued = e.submit("test", "echo hi");
    assert!(within_10s(|| {
        out(&e.qrun(&["log", "--print", &running])) == "one\n"
    }));
    // `log` with and without `--print`: the line, and an answer without it.
    let check = |id: &str, line: &str, output: &str| {
        let o = e.qrun(&["log", "--print", id]);
        let all = (o.status.code(), out(&o), err(&o));
        assert_eq!(all, (Some(0), output.into(), line.into()));
        let o = e.qrun(&["log", id]);
        assert_eq!((o.status.code(), err(&o)), (Some(0), line.into()));
        let path = out(&o);
        assert!(path.ends_with(&format!("-{id}.log\n")), "{path}");
        assert_eq!(std::fs::read_to_string(path.trim_end()).unwrap(), output);
    };
    check(&running, &still_running(&running), "one\n");
    check(
        &queued,
        &format!("qrun: task {queued} is still queued\n"),
        "",
    );

    // First, where both go to one place.
    let both = e.home.join("both");
    e.qrun_with(&["log", "--print", &running], |c| {
        let file = File::create(&both).unwrap();
        c.stdout(file.try_clone().unwrap()).stderr(file);
    });
    let both = std::fs::read_to_string(both).unwrap();
    assert_eq!(both, still_running(&running) + "one\n");

    // It changes no answer when it cannot be written, on a full disk or into a full pipe.
    let o = e.qrun_with(&["log", "--print", &running], |c| {
        let file = e.full_file(c);
        c.stderr(file);
    });
    assert_eq!((o.status.code(), out(&o)), (Some(0), "one\n".into()));
    let (_reader, writer) = full_pipe();
    let o = e.qrun_with(&["log", "--print", &running], |c| {
        c.stderr(writer);
    });
    assert_eq!((o.status.code(), out(&o)), (Some(0), "one\n".into()));

    // By somebody else's pueue.
    let tasks = TaskSelection::TaskIds(vec![0]);
    e.ask_daemon(PauseRequest { tasks, wait: false }.into());
    e.wait_for_state(&running, "Paused");
    let paused = still_running(&running).replace("running", "paused");
    check(&running, &paused, "one\n");
    e.ask_daemon(Request::Add(AddRequest {
        command: "true".into(),
        path: e.home.clone(),
        group: "default".into(),
        stashed: true,
        ..AddRequest::default()
    }));
    let stashed = "1000000002";
    check(
        stashed,
        &format!("qrun: task {stashed} is still stashed\n"),
        "",
    );

    // Not once it has ended, whether its result has been read or not.
    let tasks = TaskSelection::TaskIds(vec![0]);
    e.ask_daemon(StartRequest { tasks }.into());
    std::fs::write(go, "").unwrap();
    e.wait_for_state(&running, "Done");
    check(&running, "", "one\n");
    e.assert_wait(&running, 0, " ok ");
    let o = e.qrun(&["log", &running]);
    let line = err(&o);
    assert!(line.starts_with("qrun: saved result of task "), "{line}");
    assert_eq!(line.lines().count(), 1, "{line}");
}

/// The job ends after `log` has seen it run and copied its output. Nobody else asks for the status meanwhile. The
/// first request is whether the daemon answers, the second is that look.
#[test]
fn a_job_that_ends_while_log_runs_is_not_called_running() {
    let e = Env::new("endslog");
    let go = e.home.join("go");
    let script = format!(
        "echo one; until [ -e {} ]; do sleep 0.05; done; echo two",
        go.display()
    );
    let id = e.submit("test", &script);
    assert!(within_10s(|| {
        out(&e.qrun(&["log", "--print", &id])) == "one\n"
    }));
    let state = e.daemon_file("state.json");
    let called = e.before_last_request(&["Status", "Status", "Status"], move || {
        std::fs::write(go, "").unwrap();
        within_10s(|| std::fs::read_to_string(&state).is_ok_and(|s| !s.contains("\"Running\":{")));
    });
    let o = e.qrun(&["log", "--print", &id]);
    assert!(*called.lock().unwrap(), "log looks once only");
    let all = (o.status.code(), out(&o), err(&o));
    assert_eq!(all, (Some(0), "one\ntwo\n".into(), String::new()));
}

/// The daemon looks at its jobs in steps, and a job starts with one. So when it ends between two of them
/// depends on how long it takes, and one length could hide steps that are too long. On a busy machine a
/// single try may come late; with steps that are too long every one does.
#[test]
fn run_and_wait_return_within_a_second_of_the_end() {
    let e = Env::new("prompt");
    let end = e.home.join("end");
    let late = |command: &str, seconds: &str| {
        let script = format!("sleep {seconds}; touch {}", end.display());
        let _ = std::fs::remove_file(&end);
        let o = match command {
            "run" => e.run(&[], &["sh", "-c", &script]),
            _ => e.qrun(&["wait", &e.submit("test", &script)]),
        };
        let end = std::fs::metadata(&end).unwrap().modified().unwrap();
        let late = end.elapsed().unwrap();
        assert_eq!(o.status.code(), Some(0), "{}", err(&o));
        late
    };
    for command in ["run", "wait"] {
        for seconds in ["0.1", "1"] {
            let tries = || (0..5).map(|_| late(command, seconds));
            let prompt = tries().any(|late| late < Duration::from_secs(1));
            assert!(prompt, "{command} of a job of {seconds} s");
        }
    }
}

/// One of them collects the task, and the others find its result.
#[test]
fn several_waiters_all_get_the_result() {
    let e = Env::new("waiters");
    let id = e.submit("test", "sleep 1; echo hi; exit 3");
    let waits: Vec<_> = (0..8)
        .map(|_| {
            let mut c = e.command();
            c.args(["wait", &id]);
            Background::start(c)
        })
        .collect();
    for w in waits {
        let o = w.output();
        assert_eq!(o.status.code(), Some(3), "{}{}", out(&o), err(&o));
        assert!(out(&o).contains("qrun: 1 line\nhi\n"), "{}", out(&o));
    }
}

/// The line that says which task a saved result belongs to. `zone` is UTC or Asia/Tokyo.
fn saved_line(result: &Value, zone: &str, command: &str) -> String {
    let hours = if zone == "Asia/Tokyo" { 9 } else { 0 };
    let created = result["created_at"].as_str().unwrap();
    let created: chrono::DateTime<chrono::Utc> = created.parse().unwrap();
    let created = (created + chrono::TimeDelta::hours(hours)).format("%Y-%m-%d %H:%M:%S");
    let id = &result["id"];
    format!("qrun: saved result of task {id}, created {created}: {command}\n")
}

#[test]
fn wait_and_log_say_which_task_a_saved_result_belongs_to() {
    let e = Env::new("which");
    let script = "sleep 2\necho one\necho two\nexit 3 # 0123456789012345678901234";
    let cut = "sh -c 'sleep 2 echo one echo two exit 3 # 01234567890123456…";
    assert_eq!(e.qrun(&["status"]).status.code(), Some(0));
    let (run, id) = e.run_beside(script);
    // These see the task end, so they do not print the line. Only one of them collects the task, the
    // others read the saved result.
    let waits: Vec<_> = (0..3).map(|_| e.wait_beside(&id)).collect();
    let run = run.output();
    let report = out(&run);
    let start = "qrun: 2 lines\none\ntwo\nqrun: task ";
    assert!(report.starts_with(start), "{report}{}", err(&run));
    for w in waits {
        let o = w.output();
        assert_eq!(o.status.code(), Some(3), "{}", err(&o));
        assert_eq!(out(&o), report);
    }

    let result = &e.results(&id)[0];
    let log = PathBuf::from(result["log"].as_str().unwrap());
    let path = format!("{}\n", log.display());
    for zone in ["UTC", "Asia/Tokyo"] {
        let qrun = |args: &[&str]| e.command().env("TZ", zone).args(args).output_in_time();
        let line = saved_line(result, zone, cut);
        let o = qrun(&["wait", &id]);
        assert_eq!(o.status.code(), Some(3), "{}", err(&o));
        assert_eq!(out(&o), format!("{line}{report}"));
        let o = qrun(&["log", "--print", &id]);
        assert_eq!(out(&o), format!("{line}one\ntwo\n"));
        assert_eq!(err(&o), "");
        let o = qrun(&["log", &id]);
        assert_eq!((out(&o), err(&o)), (path.clone(), line));
    }

    // The result cannot be read, then it is not there.
    let json = log.with_extension("json");
    std::fs::write(&json, "{").unwrap();
    for _ in 0..2 {
        let o = e.qrun(&["log", &id]);
        assert_eq!(o.status.code(), Some(0));
        assert_eq!((out(&o), err(&o)), (path.clone(), String::new()));
        assert_eq!(out(&e.qrun(&["log", "--print", &id])), "one\ntwo\n");
        let o = e.qrun(&["wait", &id]);
        assert_one_error_line(&o, 125);
        assert!(err(&o).starts_with(&format!("qrun: task {id} is gone ")));
        let _ = std::fs::remove_file(&json);
    }
}

/// Each of these is collected before the next is queued, and several are created within one second.
#[test]
fn every_task_has_an_id_and_saved_files_of_its_own() {
    let e = Env::new("same");
    for n in 1..=6 {
        let o = e.run(&[], &["sh", "-c", &format!("echo {n}; exit {n}")]);
        assert_eq!(o.status.code(), Some(n), "{}", err(&o));
    }
    for n in 1..=6 {
        let id = (n - 1).to_string();
        let results = e.results(&id);
        assert_eq!(results.len(), 1, "{results:?}");
        assert_eq!(results[0]["exit"], n);
        assert_eq!(e.qrun(&["wait", &id]).status.code(), Some(n));
        let log = out(&e.qrun(&["log", "--print", &id]));
        assert!(log.ends_with(&format!(": sh -c 'echo {n}; exit {n}'\n{n}\n")));
    }
}

/// The first agent looks at its job again while the job of another agent runs.
#[test]
fn wait_log_and_cancel_leave_a_later_job_alone() {
    let e = Env::new("later");
    let first = e.submit("test", "echo first");
    assert_eq!(e.qrun(&["wait", &first]).status.code(), Some(0));
    let other = e.submit("test", "echo other; sleep 2; exit 9");
    assert_ne!(other, first);

    let o = e.qrun(&["wait", &first]);
    assert_eq!(o.status.code(), Some(0), "{}{}", out(&o), err(&o));
    assert!(out(&o).contains("\nfirst\n"), "{}", out(&o));
    let o = e.qrun(&["log", "--print", &first]);
    assert!(out(&o).ends_with("\nfirst\n"), "{}", out(&o));
    let o = e.qrun(&["cancel", &first]);
    assert_eq!(o.status.code(), Some(125), "{}", out(&o));
    assert_eq!(err(&o), format!("qrun: no task {first}\n"));

    let o = e.qrun(&["status", "--json"]);
    let v: Value = serde_json::from_str(&out(&o)).unwrap();
    assert_eq!(v[0]["id"].to_string(), other, "{v}");
    let o = e.qrun(&["wait", &other]);
    assert_eq!(o.status.code(), Some(9), "{}{}", out(&o), err(&o));
    assert!(out(&o).contains(&format!("\nqrun: task {other} failed (exit 9)")));
}

#[test]
fn a_job_that_an_attached_run_collected_keeps_its_id() {
    let e = Env::new("attach");
    let script = "sleep 1; echo first; exit 3";
    let first = e.submit("test", script);
    e.wait_for_state(&first, "Running");
    let o = e.run(&[], &["sh", "-c", script]);
    assert_eq!(o.status.code(), Some(3), "{}", err(&o));
    assert_attached_to_running(&o, &first);

    e.submit("test", "sleep 2; exit 9");
    let o = e.qrun(&["wait", &first]);
    assert_eq!(o.status.code(), Some(3), "{}{}", out(&o), err(&o));
    assert!(out(&o).contains("\nfirst\n"), "{}", out(&o));
}

#[test]
fn ids_go_on_after_a_cancel_and_a_restart_of_the_daemon() {
    let e = Env::new("goon");
    e.submit("test", "sleep 60");
    let cancelled = e.submit("test", "echo cancelled");
    assert_eq!(e.qrun(&["cancel", &cancelled]).status.code(), Some(0));
    let queued = e.submit("test", "echo queued");
    let done = e.submit("other", "exit 4");
    assert_eq!(e.qrun(&["wait", &done]).status.code(), Some(4));
    e.stop_daemon();
    let last = e.submit("other", "exit 5");

    let ids = [&cancelled, &queued, &done, &last].map(|id| id.parse::<u64>().unwrap());
    assert!(ids.is_sorted_by(|a, b| a < b), "{ids:?}");
    for (id, code) in [(cancelled, 130), (queued, 0), (done, 4), (last, 5)] {
        let o = e.qrun(&["wait", &id]);
        assert_eq!(o.status.code(), Some(code), "{id}: {}{}", out(&o), err(&o));
    }
}

/// Each of the places that ids are remembered in can be deleted.
#[test]
fn a_deleted_memory_of_ids_loses_no_job_and_gives_no_id_twice() {
    let e = Env::new("forget");
    let submit = |script: &str| e.submit("test", script).parse::<u64>().unwrap();
    let wait = |id: u64| e.qrun(&["wait", &id.to_string()]).status.code();
    let go = e.home.join("go");
    let running = submit(&format!(
        "until [ -e '{}' ]; do sleep 0.05; done; exit 3",
        go.display()
    ));
    let queued = submit("exit 4");
    let collected = e.submit("other", "exit 5").parse::<u64>().unwrap();
    assert_eq!(wait(collected), Some(5));

    // The cache. The id of a result that went with it does not come back either.
    std::fs::remove_dir_all(e.home.join("logs")).unwrap();
    std::fs::remove_file(e.home.join("lock")).unwrap();
    let second = submit("exit 6");
    assert!(second > collected, "{second}");
    assert_eq!(wait(collected), Some(125));

    // The last id.
    std::fs::remove_file(e.daemon_file("last-id")).unwrap();
    let third = submit("exit 7");
    assert!(third > second, "{third}");
    std::fs::write(&go, "").unwrap();
    for (id, code) in [(running, 3), (queued, 4), (second, 6), (third, 7)] {
        assert_eq!(wait(id), Some(code), "{id}");
    }

    // All that the daemon keeps, while the results are still there.
    e.stop_daemon();
    std::fs::remove_dir_all(e.home.join("daemon")).unwrap();
    let fourth = submit("exit 8");
    assert!(fourth > third, "{fourth}");
    for (id, code) in [(third, 7), (fourth, 8)] {
        assert_eq!(wait(id), Some(code), "{id}");
    }
}

/// Two commands meet while the lock file in the cache is deleted. One of them, `inside`, has looked at the queue and
/// not queued its job yet. The other must not get in before that: it came after the file was deleted, or it has
/// waited since before that for a lock on the deleted file, which it gets now.
/// `same` says whether their command is the same.
fn two_commands_meet_without_the_lock_file(waited: bool, same: bool) {
    let e = Env::new("nolock");
    let (ran, go) = (e.home.join("ran"), e.home.join("go"));
    e.job("true");
    // More than one can run, and the new limit is a request between the look at the queue and the job.
    e.set_limits("test = 4");
    let submit = |name: &str| {
        let (ran, go) = (ran.display(), go.display());
        let script = format!("echo {name} >>'{ran}'; until [ -e '{go}' ]; do sleep 0.05; done");
        let mut c = e.command();
        c.args(["submit", "-g", "test", "--", "sh", "-c", &script]);
        c
    };
    let (inside, other) = (submit("a"), submit(if same { "a" } else { "b" }));
    let path = e.home.join("lock");
    let start_other: Box<dyn FnOnce() -> Background + Send> = if waited {
        let old = File::open(&path).unwrap();
        old.lock().unwrap();
        let other = Background::start(other);
        // It waits for the lock by then. If not, this shows less, and does not fail.
        std::thread::sleep(Duration::from_millis(500));
        std::fs::remove_file(&path).unwrap();
        Box::new(move || {
            drop(old);
            other
        })
    } else {
        Box::new(move || {
            std::fs::remove_file(path).unwrap();
            Background::start(other)
        })
    };
    let (tx, rx) = std::sync::mpsc::channel();
    let called = e.before_request("Parallel", move || {
        let mut other = start_other();
        // On a very slow machine one that gets in may not be seen here. A command gives the daemon 5 s for an answer.
        let deadline = Instant::now() + Duration::from_millis(1500);
        let mut got_in = false;
        while !got_in && Instant::now() < deadline {
            let c = other.0.as_mut().unwrap();
            got_in = matches!(c.try_wait(), Ok(Some(_)));
            std::thread::sleep(Duration::from_millis(20));
        }
        tx.send((other, got_in)).unwrap();
    });
    let inside = Background::start(inside).output();
    let (other, got_in) = rx.recv_timeout(COMMAND_LIMIT).unwrap();
    let other = other.output();
    std::fs::write(&go, "").unwrap();
    let what = format!("waited: {waited}, same: {same}");
    let ids = [&inside, &other].map(|o| {
        assert_eq!(o.status.code(), Some(0), "{what}: {}", err(o));
        out(o).trim().to_string()
    });
    for id in &ids {
        assert_eq!(e.qrun(&["wait", id]).status.code(), Some(0), "{what}");
    }
    assert!(*called.lock().unwrap());
    let ran = std::fs::read_to_string(&ran).unwrap();
    assert_eq!(
        ran.lines().count(),
        if same { 1 } else { 2 },
        "{what}: {ran}"
    );
    assert_eq!(ids[0] == ids[1], same, "{what}: {ids:?}");
    assert!(!got_in, "{what}: it got in");
}

#[test]
fn a_lock_file_deleted_while_it_is_held_lets_no_second_command_in() {
    for same in [true, false] {
        two_commands_meet_without_the_lock_file(false, same);
    }
}

#[test]
fn a_lock_file_deleted_while_a_command_waits_for_it_lets_no_second_command_in() {
    for same in [true, false] {
        two_commands_meet_without_the_lock_file(true, same);
    }
}

/// Whoever cannot lock the daemon's directory still has the lock in the cache, and the queue.
#[test]
fn a_daemon_directory_that_cannot_be_listed_keeps_nobody_from_the_queue() {
    let e = Env::new("nolist");
    e.job("true");
    let mode = |mode| {
        let mode = PermissionsExt::from_mode(mode);
        std::fs::set_permissions(e.daemon_file(""), mode).unwrap();
    };
    mode(0o300);
    let o = e.run(&[], &["sh", "-c", "exit 3"]);
    mode(0o700);
    assert_eq!(o.status.code(), Some(3), "{}", err(&o));
}

/// The line of a command that finds a daemon whose files are gone. It names the process and the way out.
fn assert_names_the_lost_daemon(o: &Output, pid: &str) {
    assert_one_error_line(o, 125);
    let said = format!(
        ": process {pid} still runs as the daemon, but cannot be reached: its files may be gone, or it is slow to \
         start (try again; if that does not help, kill {pid} ends it and its jobs, and the next command starts"
    );
    assert!(err(o).contains(&said), "{}", err(o));
}

/// What only the tests of pruning need.
impl Env {
    /// Move every time of these tasks into the past, by this many hours. Stops the daemon for that,
    /// and the next command starts it.
    fn age(&self, tasks: &[(&str, i64)]) {
        self.stop_daemon();
        let mut state = self.state();
        for (id, hours) in tasks {
            let mut all = state["tasks"].as_object_mut().unwrap().values_mut();
            let task = all.find(|t| number(t) == *id).unwrap();
            let earlier = |time: &mut Value| {
                let t: chrono::DateTime<chrono::Local> = time.as_str().unwrap().parse().unwrap();
                *time = (t - chrono::Duration::hours(*hours)).to_rfc3339().into();
            };
            earlier(&mut task["created_at"]);
            let status = task["status"].as_object_mut().unwrap();
            let fields = status.values_mut().next().unwrap().as_object_mut().unwrap();
            let times = fields.iter_mut().filter(|(name, _)| *name != "result");
            times.for_each(|(_, time)| earlier(time));
        }
        std::fs::write(self.daemon_file("state.json"), state.to_string()).unwrap();
    }

    fn wait_for_state(&self, id: &str, word: &str) {
        let there = within_10s(|| self.task_state(id).as_deref() == Some(word));
        assert!(there, "task {id}: {:?}, not {word}", self.task_state(id));
    }

    /// How many files with the output of a task the daemon has.
    fn outputs(&self) -> usize {
        std::fs::read_dir(self.daemon_file("task_logs"))
            .unwrap()
            .count()
    }
}

const WEEK: i64 = 7 * 24;

#[test]
fn a_finished_task_that_nobody_collected_is_removed_after_a_week() {
    let e = Env::new("old");
    let submit = |script: &str| {
        let args = ["submit", "-g", "test", "--", "sh", "-c", script];
        let o = e.qrun_with(&args, |c| {
            c.env("OLD_TEST", format!("environment of {script}"));
        });
        assert_eq!(o.status.code(), Some(0), "{}", err(&o));
        out(&o).trim().to_string()
    };
    let old = submit("echo old");
    let asked = submit("echo asked; exit 3");
    let young = submit("echo young; exit 4");
    for id in [&old, &asked, &young] {
        e.wait_for_state(id, "Done");
    }
    e.age(&[(&old, WEEK + 1), (&asked, WEEK + 1), (&young, WEEK - 1)]);

    // Until the first pruning even an old one is there. This `wait` collects it, and so it prunes.
    let o = e.qrun(&["log", "--print", &asked]);
    assert_eq!(out(&o), "asked\n", "{}", err(&o));
    e.assert_wait(&asked, 3, "\nasked\n");
    assert_eq!(e.task_state(&old), None);
    let state = e.state().to_string();
    assert!(!state.contains("environment of echo old"));
    assert!(state.contains("environment of echo young"));
    assert_eq!(e.outputs(), 1);
    e.assert_wait(&asked, 3, "\nasked\n");
    let o = e.qrun(&["wait", &old]);
    assert_one_error_line(&o, 125);
    assert!(err(&o).contains(" is gone "), "{}", err(&o));

    // The younger one is as it was.
    let o = e.qrun(&["log", "--print", &young]);
    assert_eq!(out(&o), "young\n", "{}", err(&o));
    e.assert_wait(&young, 4, "\nyoung\n");
    assert_eq!(e.outputs(), 0);
}

#[test]
fn pruning_leaves_queued_and_running_tasks_alone_however_old() {
    let e = Env::new("oldq");
    let go = e.home.join("go");
    let until_go = format!("until [ -e '{}' ]; do sleep 0.05; done", go.display());
    let old = e.submit("other", "echo old");
    e.wait_for_state(&old, "Done");
    // Both are queued when the daemon stops: the first starts once the next daemon runs.
    let blocker = e.submit("test", "sleep 60");
    e.wait_for_state(&blocker, "Running");
    let running = e.submit("test", &format!("{until_go}; exit 5"));
    let queued = e.submit("test", "exit 6");
    let year = 365 * 24;
    e.age(&[(&old, year), (&running, year), (&queued, year)]);
    assert_eq!(e.qrun(&["status"]).status.code(), Some(0));
    e.wait_for_state(&running, "Running");
    e.wait_for_state(&queued, "Queued");

    let o = e.qrun(&["run", "-g", "other", "--", "true"]);
    assert_eq!(o.status.code(), Some(0), "{}", err(&o));
    assert_eq!(e.task_state(&old), None);
    assert_eq!(e.task_state(&running).as_deref(), Some("Running"));
    assert_eq!(e.task_state(&queued).as_deref(), Some("Queued"));
    std::fs::write(&go, "").unwrap();
    e.assert_wait(&running, 5, " failed (exit 5), ");
    e.assert_wait(&queued, 6, " failed (exit 6), ");
}

#[test]
fn saved_files_are_deleted_after_a_week() {
    let e = Env::new("prune");
    let logs = e.home.join("logs");
    std::fs::create_dir(&logs).unwrap();
    let (old, young) = ("20261201-080000.000000Z-3", "20261202-080000.000000Z-4");
    let kinds = ["log", "json", "part"];
    let path = |name: &str, kind| logs.join(format!("{name}.{kind}"));
    for (name, hours) in [(old, 7 * 24 + 1), (young, 7 * 24 - 1)] {
        for kind in kinds {
            write_aged(&path(name, kind), hours);
        }
    }
    let there = |name: &str| kinds.map(|kind| path(name, kind).exists());
    let id = e.submit("test", "true");
    assert_eq!(there(old), [true; 3]);
    e.assert_wait(&id, 0, "");
    assert_eq!((there(old), there(young)), ([false; 3], [true; 3]));
}

/// As in a project that `QRUN_HOME` names, which can have a `logs/` of its own.
#[test]
fn files_that_qrun_did_not_write_stay() {
    let e = Env::new("foreign");
    let logs = e.home.join("logs");
    std::fs::create_dir(&logs).unwrap();
    // The last two are names of qrun, but not files.
    let (link, folder) = (
        "20261201-080000.000000Z-1.log",
        "20261201-080000.000000Z-2.log",
    );
    let files = [
        "notes.txt",
        "server-2026-01.log",
        "fooZ-7.log",
        "20261201-080000-8.log",
        "20261201-080000.000000Z-9.log.gz",
    ];
    for name in files {
        write_aged(&logs.join(name), 30 * 24);
    }
    std::os::unix::fs::symlink("notes.txt", logs.join(link)).unwrap();
    // The age of a link cannot be set with std.
    let touch = Command::new("touch")
        .args(["-h", "-t", "202612010000"])
        .arg(logs.join(link))
        .status();
    assert!(touch.unwrap().success());
    std::fs::create_dir(logs.join(folder)).unwrap();
    let time = std::time::SystemTime::now() - Duration::from_secs(30 * 24 * 3600);
    let opened = File::open(logs.join(folder)).unwrap();
    opened.set_modified(time).unwrap();

    let o = e.qrun(&["log", "7"]);
    assert_eq!(err(&o), "qrun: no log for task 7\n");
    // Only the two names of qrun count for the id.
    let id = e.submit("test", "true");
    assert_eq!(id, "3");
    e.assert_wait(&id, 0, "");
    for name in files {
        let text = std::fs::read_to_string(logs.join(name));
        assert_eq!(text.ok().as_deref(), Some("mine"), "{name}");
    }
    assert!(logs.join(link).is_symlink() && logs.join(folder).is_dir());
}

fn write_aged(path: &Path, hours: u64) {
    std::fs::write(path, "mine").unwrap();
    let time = std::time::SystemTime::now() - Duration::from_secs(3600) * hours as u32;
    let file = File::options().write(true).open(path).unwrap();
    file.set_modified(time).unwrap();
}

#[test]
fn a_result_whose_log_was_deleted_is_gone() {
    let e = Env::new("nolog");
    let o = e.run(&[], &["true"]);
    std::fs::remove_file(log_path(&o)).unwrap();
    let wait = e.qrun(&["wait", "0"]);
    assert_one_error_line(&wait, 125);
    let gone = "qrun: task 0 is gone (cancelled or already removed?)\n";
    assert_eq!(err(&wait), gone);
    let log = e.qrun(&["log", "0"]);
    assert_one_error_line(&log, 125);
    assert_eq!(err(&log), "qrun: no log for task 0\n");
}

#[test]
fn an_id_that_cannot_be_written_down_queues_nothing() {
    let e = Env::new("noid");
    assert_eq!(e.qrun(&["status"]).status.code(), Some(0));
    std::fs::create_dir(e.daemon_file("last-id")).unwrap();
    let o = e.qrun(&["submit", "--", "true"]);
    assert_one_error_line(&o, 125);
    assert!(err(&o).starts_with("qrun: cannot write "), "{}", err(&o));
    assert_eq!(out(&e.qrun(&["status", "--json"])), "[]\n");
}

/// As on a full disk: the file can be opened, and emptied, but not written to.
#[test]
fn an_id_does_not_come_back_after_the_last_one_could_not_be_written() {
    let e = Env::new("fullid");
    e.job("true");
    // The results are pruned after a week.
    std::fs::remove_dir_all(e.home.join("logs")).unwrap();
    let submit = ["submit", "-g", "test", "--", "true"];
    let o = e.qrun_with(&submit, |c| e.limit_files(c, 0));
    assert_one_error_line(&o, 125);
    assert!(err(&o).starts_with("qrun: cannot write "), "{}", err(&o));
    assert_eq!(out(&e.qrun(&["status", "--json"])), "[]\n");
    assert_eq!(e.last_id(), "0");
    assert_eq!(e.submit("test", "true"), "1");
    // Something longer that is no number does not stay behind the next one.
    e.assert_wait("1", 0, "");
    std::fs::write(e.daemon_file("last-id"), "nonsense").unwrap();
    assert_eq!(e.submit("test", "true"), "2");
    assert_eq!(e.last_id(), "2");
}

/// Queued by a qrun from before tasks had numbers of their own, or by somebody else's pueue.
#[test]
fn a_task_that_qrun_did_not_queue_shares_no_id() {
    let e = Env::new("others");
    assert_eq!(e.submit("test", "sleep 60"), "0");
    // The second is how qrun labelled its tasks before they had numbers.
    let others = [
        ("sleep 61", Some("0 nightly")),
        ("exit 3", Some("qrun-12-34")),
        ("exit 5", None),
    ];
    for (command, label) in others {
        e.ask_daemon(Request::Add(AddRequest {
            command: command.into(),
            path: e.home.clone(),
            group: "default".into(),
            label: label.map(str::to_string),
            ..AddRequest::default()
        }));
    }
    let ids = |o: &Output| -> Vec<u64> {
        let tasks: Vec<Value> = serde_json::from_slice(&o.stdout).unwrap();
        tasks.iter().map(|t| t["id"].as_u64().unwrap()).collect()
    };
    wait_for_states(&e, &["running", "running", "queued", "queued"]);
    let status = e.qrun(&["status", "--json"]);
    assert_eq!(ids(&status), [0, 1000000001, 1000000002, 1000000003]);

    assert_eq!(e.qrun(&["cancel", "1000000001"]).status.code(), Some(0));
    for (id, code) in [("1000000001", 137), ("1000000002", 3), ("1000000003", 5)] {
        let o = e.qrun(&["wait", id]);
        assert_eq!(o.status.code(), Some(code), "{id}: {}{}", out(&o), err(&o));
    }
    // Their saved results do not move qrun's own numbers.
    assert_eq!(ids(&e.qrun(&["status", "--json"])), [0]);
    assert_eq!(e.submit("other", "exit 4"), "1");
}

/// As a qrun from before ids were unique could leave them.
#[test]
fn the_newest_of_several_saved_results_with_one_id_counts() {
    let e = Env::new("newest");
    let logs = e.home.join("logs");
    std::fs::create_dir_all(&logs).unwrap();
    let save = |id: u64, day: u64| {
        let log = logs.join(format!("202612{day}-080000.000000Z-{id}.log"));
        std::fs::write(&log, format!("day {day}\n")).unwrap();
        let result = serde_json::json!({
            "id": id, "group": "test", "command": "true", "dir": "/",
            "created_at": format!("2026-12-{day}T08:00:00+00:00"), "result": "failed",
            "exit": day, "waited_s": 0.0, "ran_s": 0.0, "log": log,
        });
        std::fs::write(log.with_extension("json"), result.to_string()).unwrap();
    };
    // Whichever was written last.
    for (id, days) in [(7, [20, 21]), (8, [21, 20])] {
        days.iter().for_each(|day| save(id, *day));
        let id = id.to_string();
        let o = e.qrun(&["log", "--print", &id]);
        assert!(out(&o).ends_with("\nday 21\n"), "{}{}", out(&o), err(&o));
        assert_eq!(e.qrun(&["wait", &id]).status.code(), Some(21));
    }
}

#[test]
fn a_waiter_does_not_report_the_result_of_another_task() {
    let e = Env::new("other");
    assert_eq!(e.qrun(&["status"]).status.code(), Some(0));
    let (run, id) = e.run_beside("sleep 1; exit 0");
    // Waits for the lock, which `run` holds until it knows the creation time of its task.
    assert_eq!(e.qrun(&["log", &id]).status.code(), Some(0));
    let pid = run.0.as_ref().unwrap().id().to_string();
    signal(&pid, "-STOP");
    assert_eq!(e.qrun(&["wait", &id]).status.code(), Some(0));

    let mut result = e.results(&id).remove(0);
    let json = PathBuf::from(result["log"].as_str().unwrap()).with_extension("json");
    result["created_at"] = "2026-12-18T20:00:00Z".into();
    result["exit"] = 7.into();
    std::fs::write(json, result.to_string()).unwrap();
    signal(&pid, "-CONT");
    let o = run.output();
    assert_eq!(o.status.code(), Some(125), "{}{}", out(&o), err(&o));
    assert_eq!(out(&o), "");
    let gone = format!("qrun: task {id} is gone (cancelled or already removed?)\n");
    assert!(err(&o).ends_with(&gone), "{}", err(&o));
}

#[test]
fn saved_results_do_not_depend_on_the_time_zone() {
    let e = Env::new("zone");
    let start = |zone: &str, args: &[&str]| {
        let mut c = e.command();
        c.env("TZ", zone).args(args);
        Background::start(c)
    };
    let id = e.submit("test", "sleep 1; echo hi; exit 3");
    let waits = ["UTC", "Asia/Tokyo"].map(|zone| start(zone, &["wait", &id]));
    for w in waits {
        let o = w.output();
        assert_eq!(o.status.code(), Some(3), "{}{}", out(&o), err(&o));
    }

    for zone in ["UTC", "Asia/Tokyo"] {
        let o = start(zone, &["wait", &id]).output();
        assert_eq!(o.status.code(), Some(3), "{}{}", out(&o), err(&o));
    }
}

/// The daemon cannot save its queue, and says so.
#[test]
fn an_error_answer_from_the_daemon_is_one_line() {
    let e = Env::new("answer");
    assert_eq!(e.qrun(&["status"]).status.code(), Some(0));
    let dir = e.home.join("daemon");
    let set_mode = |m| std::fs::set_permissions(&dir, PermissionsExt::from_mode(m)).unwrap();
    set_mode(0o500);
    let o = e.run(&[], &["true"]);
    set_mode(0o700);
    assert_one_error_line(&o, 125);
    assert_eq!(err(&o), format!("qrun: not queued: {}\n", e.cannot_save()));
}

#[test]
fn a_variable_that_is_not_utf8_is_left_out() {
    let e = Env::new("badenv");
    let script = "echo \"[${QRUN_TEST_BAD-unset}] [$QRUN_TEST_GOOD]\"";
    let o = e
        .command()
        .args(["run", "--", "sh", "-c", script])
        .env("QRUN_TEST_BAD", OsStr::from_bytes(b"a\xff"))
        .env(OsStr::from_bytes(b"QRUN_TEST_\xff"), "name")
        .env("QRUN_TEST_GOOD", "gr\u{fc}n")
        .output_in_time();
    assert_eq!(o.status.code(), Some(0), "{}", err(&o));
    assert!(out(&o).contains("[unset] [gr\u{fc}n]\n"), "{}", out(&o));
}

#[test]
fn the_pueue_program_is_not_used() {
    let e = Env::new("nopueue");
    let bin = e.home.join("bin");
    std::fs::create_dir(&bin).unwrap();
    let called = e.home.join("called");
    for name in ["pueue", "pueued"] {
        let script = format!("#!/bin/sh\necho {name} >> '{}'\nexit 1\n", called.display());
        std::fs::write(bin.join(name), script).unwrap();
        std::fs::set_permissions(bin.join(name), PermissionsExt::from_mode(0o755)).unwrap();
    }
    let path = format!("{}:/usr/bin:/bin", bin.display());
    for args in [&["run", "--", "echo", "hi"][..], &["status"], &["log", "0"]] {
        let o = e
            .command()
            .args(args)
            .env("PATH", &path)
            .env("QRUN_PUEUE", bin.join("pueue"))
            .output_in_time();
        assert_eq!(o.status.code(), Some(0), "{args:?}: {}", err(&o));
    }
    assert!(!called.exists());
}

/// SIGSTOP: the daemon accepts connections and never answers.
#[test]
fn a_frozen_daemon_does_not_block_for_ever() {
    let e = Env::new("frozen");
    assert_eq!(e.qrun(&["status"]).status.code(), Some(0));
    let pid = e.daemon_pid().unwrap();
    let size = e.fill_log();
    signal(&pid, "-STOP");
    let mut c = e.command();
    c.arg("status");
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || tx.send(c.output().unwrap()));
    let o = rx.recv_timeout(Duration::from_secs(60));
    signal(&pid, "-CONT");
    let o = o.expect("an answer within a minute");
    assert_one_error_line(&o, 125);
    assert!(err(&o).contains("no answer within "), "{}", err(&o));

    // The same daemon is used again once it answers.
    assert_eq!(e.qrun(&["status"]).status.code(), Some(0));
    assert_eq!(e.daemon_pid(), Some(pid));
    assert!(e.log_size() >= size, "the log was started afresh");
}

/// The socket is there, but the system refuses more connections than fit in its queue. That daemon has hung and is not lost.
#[cfg(target_os = "macos")]
#[test]
fn a_frozen_daemon_that_refuses_connections_is_not_called_lost() {
    use std::os::unix::net::UnixStream;
    let e = Env::new("full");
    assert_eq!(e.qrun(&["status"]).status.code(), Some(0));
    let pid = e.daemon_pid().unwrap();
    signal(&pid, "-STOP");
    let connect = || UnixStream::connect(e.daemon_file("socket"));
    let open: Vec<_> = std::iter::from_fn(|| connect().ok()).take(2000).collect();
    let refused = connect().map_err(|e| e.kind());
    let o = e.qrun(&["status"]);
    signal(&pid, "-CONT");
    assert_eq!(refused.err(), Some(std::io::ErrorKind::ConnectionRefused));
    drop(open);
    assert_one_error_line(&o, 125);
    let said = format!(": no answer in 10s from process {pid}: cannot connect to ");
    assert!(err(&o).contains(&said), "{}", err(&o));
    assert!(!err(&o).contains("kill"), "{}", err(&o));
}

/// Linux lets `connect` wait for a free place in the queue of the socket instead, without a limit of its own.
#[cfg(target_os = "linux")]
#[test]
fn a_frozen_daemon_with_a_full_queue_does_not_block_for_ever() {
    use socket2::{Domain, SockAddr, Socket, Type};
    let e = Env::new("full");
    assert_eq!(e.qrun(&["status"]).status.code(), Some(0));
    let pid = e.daemon_pid().unwrap();
    signal(&pid, "-STOP");
    // Until all of its threads have stopped it may still accept, which makes room again.
    let threads = PathBuf::from(format!("/proc/{pid}/task"));
    let stopped = |thread: std::io::Result<std::fs::DirEntry>| {
        let status = std::fs::read_to_string(thread.unwrap().path().join("status")).unwrap();
        status.contains("\nState:\tT")
    };
    assert!(within_10s(|| {
        std::fs::read_dir(&threads).unwrap().all(stopped)
    }));
    let address = SockAddr::unix(e.daemon_file("socket")).unwrap();
    // A connection keeps its place in the queue after this end is closed.
    let connect = || {
        let socket = Socket::new(Domain::UNIX, Type::STREAM, None)?;
        socket.set_nonblocking(true)?;
        socket.connect(&address)
    };
    let full = (0..100_000).find_map(|_| connect().err()).map(|e| e.kind());
    let o = e.qrun(&["status"]);
    signal(&pid, "-CONT");
    assert_eq!(full, Some(std::io::ErrorKind::WouldBlock));
    assert_one_error_line(&o, 125);
    let said = format!(": no answer in 10s from process {pid}: no answer within 5s");
    assert!(err(&o).contains(&said), "{}", err(&o));

    // The same daemon is used again once it answers.
    assert_eq!(e.qrun(&["status"]).status.code(), Some(0));
    assert_eq!(e.daemon_pid(), Some(pid));
}

/// What only the tests of the daemon's log need.
impl Env {
    fn log_size(&self) -> u64 {
        let log = std::fs::metadata(self.daemon_file("daemon.log"));
        log.expect("the daemon's log").len()
    }

    /// Make the log so large that the next daemon starts it afresh. Returns its size.
    fn fill_log(&self) -> u64 {
        let log = OpenOptions::new()
            .append(true)
            .open(self.daemon_file("daemon.log"));
        log.unwrap().write_all(&[b'\n'; 1_100_000]).unwrap();
        self.log_size()
    }
}

/// Without its secret, or with an empty one, nobody can ask the daemon anything. The line gives a way out that works.
#[test]
fn a_daemon_without_its_secret_is_named() {
    std::thread::scope(|s| {
        for deleted in [true, false] {
            s.spawn(move || {
                let e = Env::new("nosecret");
                assert_eq!(e.qrun(&["status"]).status.code(), Some(0));
                let pid = e.daemon_pid().unwrap();
                let secret = e.daemon_file("shared_secret");
                if deleted {
                    std::fs::remove_file(&secret).unwrap();
                } else {
                    File::create(&secret).unwrap();
                }
                assert_names_the_lost_daemon(&e.qrun(&["status"]), &pid);
                signal(&pid, "-TERM");
                let o = e.run(&[], &["echo", "hi"]);
                assert_eq!(o.status.code(), Some(0), "{}", err(&o));
                assert_ne!(e.daemon_pid(), Some(pid));
            });
        }
    });
}

/// What pueue makes: 512 letters and digits. Only its owner may read it.
fn assert_whole_secret(path: &Path) -> Vec<u8> {
    let secret = std::fs::read(path).unwrap();
    assert_eq!(secret.len(), 512);
    assert!(secret.iter().all(u8::is_ascii_alphanumeric));
    let mode = std::fs::metadata(path).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o600);
    secret
}

#[test]
fn a_daemon_replaces_only_a_secret_that_is_cut_short() {
    let e = Env::new("secret");
    let path = e.daemon_file("shared_secret");
    assert_eq!(e.qrun(&["status"]).status.code(), Some(0));
    let mut last = std::fs::read(&path).unwrap();
    let mut umasks = BTreeSet::new();
    for length in [0, 4, 511] {
        e.stop_daemon();
        std::fs::write(&path, &last[..length]).unwrap();
        let o = e.run(&[], &["sh", "-c", "umask"]);
        assert_eq!(o.status.code(), Some(0), "{length}: {}", err(&o));
        umasks.insert(out(&o).lines().nth(1).unwrap().to_string());
        let new = assert_whole_secret(&path);
        assert_ne!(new[..4], last[..4], "{length}");
        last = new;
    }
    // A whole one stays.
    e.stop_daemon();
    let o = e.run(&[], &["sh", "-c", "umask"]);
    assert_eq!(std::fs::read(&path).unwrap(), last);
    // To make one changes nothing for the jobs.
    umasks.insert(out(&o).lines().nth(1).unwrap().to_string());
    assert_eq!(umasks.len(), 1, "{umasks:?}");

    // qrun makes no links, so this one is somebody's choice.
    e.stop_daemon();
    let target = e.home.join("target");
    std::fs::write(&target, "abcd").unwrap();
    std::fs::remove_file(&path).unwrap();
    std::os::unix::fs::symlink(&target, &path).unwrap();
    assert_eq!(e.qrun(&["status"]).status.code(), Some(0));
    assert_eq!(std::fs::read_link(&path).unwrap(), target);
    assert_eq!(std::fs::read(&target).unwrap(), b"abcd");
}

/// A limit on the size of files plays the full disk: the secret is the first file with more than 100 bytes.
#[test]
fn a_secret_that_cannot_be_written_whole_is_not_left_behind() {
    let e = Env::new("fullsecret");
    let mut c = e.command();
    c.arg("daemon");
    // SAFETY: only async-signal-safe system calls, with a pointer to a local.
    unsafe {
        c.pre_exec(|| {
            // Otherwise the signal ends the process before the write can fail.
            libc::signal(libc::SIGXFSZ, libc::SIG_IGN);
            let limit = libc::rlimit {
                rlim_cur: 100,
                rlim_max: 100,
            };
            match libc::setrlimit(libc::RLIMIT_FSIZE, &limit) {
                0 => Ok(()),
                _ => Err(std::io::Error::last_os_error()),
            }
        });
    }
    let o = c.output_in_time();
    assert_eq!(o.status.code(), Some(125), "{}", err(&o));
    let said = err(&o);
    assert!(
        said.starts_with("qrun: cannot make the daemon's secret: "),
        "{said}"
    );
    assert!(!e.daemon_file("shared_secret").exists());

    let o = e.run(&[], &["echo", "hi"]);
    assert_eq!(o.status.code(), Some(0), "{}", err(&o));
    assert_whole_secret(&e.daemon_file("shared_secret"));
}

/// It accepts connections, but without its secret nobody can ask it anything.
#[test]
fn a_command_leaves_the_log_of_a_living_daemon_alone() {
    let e = Env::new("livelog");
    assert_eq!(e.qrun(&["status"]).status.code(), Some(0));
    let pid = e.daemon_pid().unwrap();
    let size = e.fill_log();
    let (secret, away) = (e.daemon_file("shared_secret"), e.daemon_file("away"));
    std::fs::rename(&secret, &away).unwrap();
    let o = e.qrun(&["status"]);
    std::fs::rename(&away, &secret).unwrap();
    assert_names_the_lost_daemon(&o, &pid);
    let added = e.log_size().checked_sub(size).expect("the whole log");
    assert!(added < 10_000, "{added} bytes more");
    assert_eq!(e.qrun(&["status"]).status.code(), Some(0));
    assert_eq!(e.daemon_pid(), Some(pid));
}

#[test]
fn a_new_daemon_starts_a_large_log_afresh() {
    let e = Env::new("newlog");
    assert_eq!(e.qrun(&["status"]).status.code(), Some(0));
    e.fill_log();
    e.stop_daemon();
    assert_eq!(e.qrun(&["status"]).status.code(), Some(0));
    assert!(e.log_size() < 10_000, "{} bytes", e.log_size());

    // Also one that fails, and its reason is found.
    e.fill_log();
    e.stop_daemon();
    std::fs::remove_file(e.daemon_file("pueue.yml")).unwrap();
    std::fs::create_dir(e.daemon_file("pueue.yml")).unwrap();
    let o = e.qrun(&["status"]);
    assert_one_error_line(&o, 125);
    let reason = "cannot write the daemon's config: ";
    assert!(err(&o).contains(reason), "{}", err(&o));
    assert!(e.log_size() < 10_000, "{} bytes", e.log_size());
}

/// What only the tests of the idle daemon and of other builds need.
impl Env {
    /// Let the daemons of this test end after this many idle milliseconds, instead of 10 minutes.
    /// Not a setting for users.
    fn idle_limit(&self, ms: u32) {
        std::fs::create_dir_all(self.home.join("daemon")).unwrap();
        std::fs::write(self.daemon_file("idle-ms"), ms.to_string()).unwrap();
    }

    /// Whether the daemon has ended by itself, which removes its `pueue.pid`.
    fn daemon_ended(&self) -> bool {
        !self.daemon_file("pueue.pid").exists()
    }

    /// Add a task without the help of qrun, which would start the group. Returns its id.
    fn add_task(&self, stashed: bool) -> String {
        let request = AddRequest {
            command: "sleep 60".into(),
            path: self.home.clone(),
            group: "test".into(),
            label: Some("7 qrun-added".into()),
            stashed,
            ..AddRequest::default()
        };
        self.ask_daemon(request.into());
        "7".into()
    }

    /// Another build of qrun: at another path, and not the same bytes. A shell writes it, because a
    /// file that this process has open for writing could not be run.
    fn other_build(&self) -> PathBuf {
        let other = self.home.join("other/qrun");
        let script = "mkdir \"${1%/*}\" && cp \"$0\" \"$1\" && echo >>\"$1\"";
        let mut c = Command::new("sh");
        c.args(["-c", script, env!("CARGO_BIN_EXE_qrun")])
            .arg(&other);
        assert!(c.status().unwrap().success());
        other
    }
}

/// The result of a job that nobody has collected does not keep the daemon alive, and is still there
/// with the next one. It does not end long before its limit.
#[test]
fn an_idle_daemon_ends_itself_and_keeps_the_results() {
    let e = Env::new("idle");
    e.idle_limit(4000);
    // The job ends only once the process id is known. On a machine under load the end of `submit` and the look for
    // the id can take longer than the limit, and the daemon could otherwise have ended itself by then, and rightly.
    let go = e.home.join("go");
    let script = format!(
        "until [ -e '{}' ]; do sleep 0.05; done; echo kept; exit 7",
        go.display()
    );
    let id = e.submit("test", &script);
    let pid = e.daemon_pid().expect("a running daemon");
    let go_at = Instant::now();
    std::fs::write(go, "").unwrap();
    assert!(within_10s(|| process(&pid).is_none()), "it still runs");
    // Half of it, because the daemon counts from its last look at the job, which can be before this.
    let idle = go_at.elapsed();
    assert!(idle > Duration::from_millis(2000), "only {idle:?}");
    assert!(e.daemon_ended(), "it did not end as on SIGTERM");
    assert_eq!(e.task_state(&id).as_deref(), Some("Done"));
    let o = e.qrun(&["wait", &id]);
    assert_eq!(o.status.code(), Some(7), "{}{}", out(&o), err(&o));
    assert!(out(&o).contains("kept\n"), "{}", out(&o));
}

/// A `wait` that has to start the daemon looks at its task before that daemon can end itself, however short the limit
/// is and however slow the machine. Otherwise it starts one after the other. The second one here is for the case that
/// the first ends before the result is collected.
///
/// The `wait` is made slow: it is stopped nearly all of the time, and longer than an idle daemon lives here.
#[test]
fn a_slow_wait_does_not_start_one_daemon_after_the_other() {
    let e = Env::new("slowwait");
    e.idle_limit(0);
    let id = e.submit("test", "echo kept; exit 7");
    assert!(within_10s(|| e.daemon_ended()), "it still runs");
    let starts = || {
        let log = std::fs::read_to_string(e.daemon_file("daemon.log")).unwrap();
        log.matches("Using unix socket at").count()
    };
    let before = starts();
    assert!(before > 0, "no start in the log");
    let mut wait = e.wait_beside(&id);
    let pid = wait.0.as_ref().unwrap().id().to_string();
    let mut ended = || matches!(wait.0.as_mut().unwrap().try_wait(), Ok(Some(_)));
    while !ended() && starts() - before <= 2 {
        // It is not collected before `ended`, so the number stays its own.
        signal(&pid, "-STOP");
        std::thread::sleep(Duration::from_millis(100));
        signal(&pid, "-CONT");
        std::thread::sleep(Duration::from_millis(10));
    }
    let o = wait.output();
    let more = starts() - before;
    assert!((1..=2).contains(&more), "{more} daemons");
    assert_eq!(o.status.code(), Some(7), "{}{}", out(&o), err(&o));
    assert!(out(&o).contains("kept\n"), "{}", out(&o));
}

/// One test for each state, in one daemon each, so that no state hides behind another. Beside them is a daemon that has
/// no task, and the limit that users have.
#[test]
fn an_unfinished_task_keeps_the_daemon_alive() {
    let queued = |e: &Env| {
        // Every command of qrun would let the group go on.
        e.pause_group();
        e.add_task(false)
    };
    let running = |e: &Env| e.submit("test", "sleep 60");
    let paused = |e: &Env| {
        let id = e.submit("test", "sleep 60");
        assert!(within_10s(
            || e.task_state(&id).as_deref() == Some("Running")
        ));
        e.pause_group();
        id
    };
    let stashed = |e: &Env| e.add_task(true);
    type Hold<'a> = &'a (dyn Fn(&Env) -> String + Sync);
    let states: [(&str, Hold); 4] = [
        ("Queued", &queued),
        ("Running", &running),
        ("Paused", &paused),
        ("Stashed", &stashed),
    ];
    std::thread::scope(|s| {
        s.spawn(|| {
            let e = Env::new("holdUsual");
            assert_eq!(e.qrun(&["status"]).status.code(), Some(0));
            let pid = e.daemon_pid().expect("a running daemon");
            std::thread::sleep(Duration::from_millis(3500));
            assert_eq!(e.daemon_pid(), Some(pid), "the usual limit");
        });
        for (state, hold) in states {
            s.spawn(move || {
                let e = Env::new(&format!("hold{state}"));
                e.idle_limit(2000);
                // Creates the group.
                let o = e.run(&[], &["true"]);
                assert_eq!(o.status.code(), Some(0), "{}", err(&o));
                let id = hold(&e);
                let pid = e.daemon_pid().unwrap();
                std::thread::sleep(Duration::from_millis(3500));
                assert_eq!(e.task_state(&id).as_deref(), Some(state));
                assert_eq!(e.daemon_pid(), Some(pid.clone()), "{state}");
                // Once the task is gone, nothing else does.
                let o = e.qrun(&["cancel", &id]);
                assert_eq!(o.status.code(), Some(0), "{}", err(&o));
                assert!(within_10s(|| process(&pid).is_none()), "{state}");
            });
        }
    });
}

/// The way that the docs give for a job to start something that outlives it.
#[test]
fn what_has_left_its_job_outlives_the_daemon() {
    let detached = if cfg!(target_os = "macos") {
        "set -m; sleep 60"
    } else {
        "setsid sleep 60"
    };
    for end in ["idle", "-TERM", "-KILL"] {
        let e = Env::new(&format!("left{end}"));
        if end == "idle" {
            e.idle_limit(500);
        }
        let file = e.home.join("left");
        let script = format!("{detached} >/dev/null 2>&1 & echo $! >'{}'", file.display());
        let o = e.run(&[], &["sh", "-c", &script]);
        assert_eq!(o.status.code(), Some(0), "{}{}", out(&o), err(&o));
        // It leads a process group of its own.
        let left = e.job_group("left");
        if end != "idle" {
            signal(&e.daemon_pid().expect("a running daemon"), end);
        }
        assert!(within_10s(|| e.daemon_pid().is_none()), "{end}");
        // Also not a moment later, or by the next daemon.
        std::thread::sleep(Duration::from_millis(300));
        assert_eq!(e.qrun(&["status"]).status.code(), Some(0));
        assert_eq!(left.processes(), [left.0.as_str()], "{end}");
    }
}

impl Env {
    /// The queue in a folder of this test.
    fn queue_in(&self, name: &str) -> Env {
        Env {
            group: self.group,
            home: self.home.join(name),
        }
    }

    /// The commands in the queue file, without those of another one that this test calls `other`.
    fn holds(&self, other: &str) -> bool {
        std::fs::read_to_string(self.daemon_file("state.json")).is_ok_and(|s| s.contains(other))
    }
}

/// The whole `QRUN_HOME` was moved. The daemon goes on in it, with its queue. At the old path no command makes a folder,
/// and nothing is written into one that a person has made.
#[test]
fn a_moved_queue_has_one_daemon_and_runs_its_jobs_once() {
    let e = Env::new("movedq");
    let (began, starts) = (e.home.join("began"), e.home.join("starts"));
    let before = e.queue_in("q");
    let blocks = format!("echo >'{}'; {}", began.display(), e.until("go"));
    before.submit("test", &blocks);
    let next = before.submit("test", &format!("echo x >>'{}'", starts.display()));
    let pid = before.daemon_pid().expect("a running daemon");
    assert!(within_10s(|| began.exists()), "the job does not run");
    before.wait_for_state("0", "Running");
    // Dropped first, so that nothing is left at the path.
    let after = e.queue_in("q-old");
    std::fs::rename(&before.home, &after.home).unwrap();

    let refused = before.qrun(&["submit", "-g", "test", "--", "true"]);
    assert!(!before.home.exists(), "made again: {}", err(&refused));
    assert_one_error_line(&refused, 125);
    let now = after.home.canonicalize().unwrap();
    let said = format!(
        "process {pid} still runs as the daemon, but its folder was moved to {}: move it back, or set QRUN_HOME={} to",
        now.join("daemon").display(),
        now.display()
    );
    assert!(err(&refused).contains(&said), "{}", err(&refused));

    // By hand.
    std::fs::create_dir_all(before.home.join("daemon")).unwrap();
    e.make("go");
    let o = after.qrun(&["wait", &next]);
    assert_eq!(o.status.code(), Some(0), "{}{}", out(&o), err(&o));
    let o = after.qrun(&["status"]);
    assert_eq!(out(&o), "qrun: queue empty\n", "{}", err(&o));
    assert_eq!(after.daemon_pid(), Some(pid), "another daemon");
    let written = std::fs::read_dir(before.home.join("daemon"))
        .unwrap()
        .count();
    assert_eq!((e.lines("starts"), written), (1, 0));
}

/// A command that waits for the end of a daemon whose folder is gone sees that it is back.
#[test]
fn a_queue_that_is_moved_back_goes_on() {
    let e = Env::new("movedb");
    let q = e.queue_in("q");
    q.submit("test", &e.until("go"));
    let pid = q.daemon_pid().expect("a running daemon");
    // Also if it cannot be moved back.
    let _lost = Unreachable(pid.clone());
    let away = e.home.join("away");
    std::fs::rename(&q.home, &away).unwrap();
    let mut c = q.command();
    c.args(["submit", "-g", "test", "--", "true"]);
    let submit = Background::start(c);
    std::thread::sleep(Duration::from_millis(500));
    // This would fail if the command had made the folder again.
    std::fs::rename(&away, &q.home).unwrap();
    let o = submit.output_within_10s();
    e.make("go");
    assert_eq!(
        (o.status.code(), out(&o)),
        (Some(0), "1\n".into()),
        "{}",
        err(&o)
    );
    assert_eq!(q.qrun(&["wait", "1"]).status.code(), Some(0));
    assert_eq!(q.daemon_pid(), Some(pid));
}

/// `QRUN_HOME` is a link that is turned to another folder while its daemon has jobs.
#[test]
fn a_link_that_is_turned_leaves_each_queue_its_own_daemon() {
    let e = Env::new("turned");
    let [link, one, two] = ["link", "one", "two"].map(|name| e.queue_in(name));
    for q in [&one, &two] {
        std::fs::create_dir(&q.home).unwrap();
    }
    let turn = |to: &str| {
        let _ = std::fs::remove_file(&link.home);
        std::os::unix::fs::symlink(to, &link.home).unwrap();
    };
    turn("one");
    link.submit("test", &format!("{}; : of-one", e.until("go")));
    let next = link.submit("test", "exit 3 # of-one");
    let first = one.daemon_pid().expect("a running daemon");
    turn("two");
    link.submit("test", &format!("{}; : of-two", e.until("go-two")));
    link.submit("test", "exit 4 # of-two");
    let second = two.daemon_pid().expect("a second daemon");
    assert_ne!(first, second);

    // The first daemon saves its queue whenever a job ends or starts.
    e.make("go");
    let o = one.qrun(&["wait", &next]);
    assert_eq!(o.status.code(), Some(3), "{}{}", out(&o), err(&o));
    assert!(two.holds("of-two") && !two.holds("of-one"), "overwritten");
    e.make("go-two");
    assert_eq!(link.qrun(&["wait", "1"]).status.code(), Some(4));
    assert!(!one.holds("of-two"));
    let now = [&one, &two].map(|q| q.daemon_pid());
    assert_eq!(now, [Some(first), Some(second)]);
    // Or its end would be that of the daemon in the other folder.
    std::fs::remove_file(&link.home).unwrap();
}

/// `daemon/` was moved away under a daemon with a running job, and a command has started a second
/// daemon at the path. The first must not take the empty queue of the second for its own.
/// No command starts a second one, but `qrun daemon` by hand does.
#[test]
fn a_daemon_whose_directory_was_moved_does_not_end_under_its_job() {
    let e = Env::new("moved");
    e.idle_limit(500);
    let (began, done) = (e.home.join("began"), e.home.join("done"));
    let (b, d) = (began.display(), done.display());
    // It starts the first daemon as well, which then has the job before it can end itself.
    let id = e.submit(
        "test",
        &format!("echo >'{b}'; {}; echo >'{d}'", e.until("go")),
    );
    let first_pid = e.daemon_pid().expect("a running daemon");
    let first = Unreachable(first_pid.clone());
    // Not only the state `Running`, which can come before the job is recorded in the directory. And not only the
    // file, which can come before the daemon has saved the queue there.
    assert!(within_10s(|| began.exists()), "the job does not run");
    e.wait_for_state(&id, "Running");
    std::fs::rename(e.home.join("daemon"), e.home.join("away")).unwrap();
    let mut c = e.command();
    c.arg("daemon");
    let second = Background::start(c);
    assert!(within_10s(|| e.daemon_file("socket").exists()));
    let o = e.qrun(&["status"]);
    assert_eq!(o.status.code(), Some(0), "{}", err(&o));
    let second_pid = e.daemon_pid();
    assert!(second_pid.is_some() && second_pid != Some(first_pid.clone()));

    // Four times its limit.
    std::thread::sleep(Duration::from_secs(2));
    assert!(process(&first_pid).is_some(), "the first daemon ended");
    e.make("go");
    assert!(within_10s(|| done.exists()), "the job was killed");
    // Now it is idle, and it can ask itself although its directory is elsewhere. It takes nothing away from the second one.
    let ended = within_10s(|| process(&first_pid).is_none());
    drop(first);
    assert!(ended, "still running");
    assert_eq!(e.daemon_pid(), second_pid);
    assert!(e.daemon_file("socket").exists());
    e.stop_daemon();
    second.output();
}

/// A daemon that no command finds any more. It is ended when this is dropped.
struct Unreachable(String);

impl Drop for Unreachable {
    fn drop(&mut self) {
        // The number of a daemon that has ended can be that of another process by now.
        if process(&self.0).is_none() {
            return;
        }
        let _ = Command::new("kill").args(["-TERM", &self.0]).status();
        if !within_10s(|| process(&self.0).is_none()) {
            let _ = Command::new("kill").args(["-KILL", &self.0]).status();
        }
    }
}

/// Wait until the daemon ends itself, while no command runs: nobody else takes the lock of the
/// commands then. True if the lock was seen taken, false if the daemon was gone before that.
fn sees_the_lock_taken(e: &Env, lock: &std::fs::File) -> bool {
    let mut taken = false;
    let ends = within_10s(|| {
        // The daemon can be gone a few milliseconds after it took the lock.
        for _ in 0..20 {
            taken = lock.try_lock().is_err();
            if taken {
                break;
            }
            lock.unlock().unwrap();
            std::thread::sleep(Duration::from_millis(1));
        }
        taken || e.daemon_ended()
    });
    assert!(ends, "the daemon does not end itself");
    taken
}

/// The daemon must take the lock and keep it until its end, or a job could be queued after its last look and be
/// killed with it. The lock is two, the file and the daemon's directory, and the rounds take turns with them. While somebody else has the lock it tries many times and may not end, so one that does without the
/// lock now and then is found in the first round. A round in which the lock was not seen taken after that says nothing
/// of how long it is kept, and how many of those there are depends on the machine. So the rounds go on until enough
/// have shown something.
#[test]
fn a_daemon_that_ends_itself_keeps_the_commands_out() {
    let e = Env::new("endlock");
    e.idle_limit(300);
    let (mut seen, mut round) = (0, 0);
    while seen < 4 {
        assert!(round < 20, "seen only {seen} times");
        round += 1;
        assert_eq!(e.qrun(&["status"]).status.code(), Some(0));
        let name = ["lock", "daemon"][round % 2];
        let lock = std::fs::File::open(e.home.join(name)).unwrap();
        lock.lock().unwrap();
        // On a very slow machine it can have ended before that.
        if e.daemon_ended() {
            continue;
        }
        std::thread::sleep(Duration::from_millis(900));
        assert!(
            !e.daemon_ended(),
            "round {round}: it ended without the lock ({name})"
        );
        lock.unlock().unwrap();
        seen += u32::from(sees_the_lock_taken(&e, &lock));
        lock.lock().unwrap();
        assert!(e.daemon_ended(), "round {round}: the lock came too early");
    }
}

/// Jobs are queued at the very moment the daemon ends itself: in every other round once it holds the
/// lock of the commands, otherwise around the time at which it takes its last look. Each job has to
/// run once, and end well.
///
/// How many rounds fit in a time, and how many of them meet such a moment, depends on the machine. So the rounds go on
/// until enough have, in all homes together.
#[test]
fn no_job_is_lost_or_run_twice_when_the_daemon_ends_itself() {
    const LIMIT: u64 = 200;
    let (hits, daemons) = (AtomicUsize::new(0), AtomicUsize::new(0));
    let shown = || {
        (
            hits.load(Ordering::Relaxed),
            daemons.load(Ordering::Relaxed),
        )
    };
    let enough = || shown().0 >= 4 && shown().1 >= 8;
    let rounds = |worker: u64| {
        let e = Env::new(&format!("race{worker}"));
        e.idle_limit(LIMIT as u32);
        // Side by side, for more rounds in the same time.
        e.set_limits("test = 3");
        assert_eq!(e.qrun(&["status"]).status.code(), Some(0));
        let lock = std::fs::File::open(e.home.join("lock")).unwrap();
        let ran = e.home.join("ran");
        let (mut jobs, mut seen) = (vec![], std::collections::HashSet::new());
        let deadline = Instant::now() + Duration::from_secs(6);
        for round in 0..60 {
            if Instant::now() > deadline && enough() {
                break;
            }
            if round % 2 == 0 {
                let hit = sees_the_lock_taken(&e, &lock);
                hits.fetch_add(usize::from(hit), Ordering::Relaxed);
            } else {
                let ms = (round * 37 + worker * 53) % LIMIT;
                std::thread::sleep(Duration::from_millis(ms));
            }
            let submits: Vec<_> = (0..3)
                .map(|i| {
                    let name = format!("{round}-{i}");
                    let script = format!("echo {name} >>'{}'", ran.display());
                    let mut c = e.command();
                    c.args(["submit", "-g", "test", "--", "sh", "-c", &script]);
                    (name, Background::start(c))
                })
                .collect();
            let waits: Vec<_> = submits
                .into_iter()
                .map(|(name, submit)| {
                    let o = submit.output();
                    assert_eq!(o.status.code(), Some(0), "{name}: {}", err(&o));
                    (name, e.wait_beside(out(&o).trim()))
                })
                .collect();
            for (name, wait) in waits {
                let o = wait.output();
                assert_eq!(o.status.code(), Some(0), "{name}: {}{}", out(&o), err(&o));
                jobs.push(name);
            }
            if e.daemon_pid().is_some_and(|pid| seen.insert(pid)) {
                daemons.fetch_add(1, Ordering::Relaxed);
            }
        }
        let text = std::fs::read_to_string(&ran).unwrap();
        let mut ran: Vec<_> = text.lines().map(String::from).collect();
        ran.sort();
        jobs.sort();
        assert_eq!(ran, jobs);
    };
    std::thread::scope(|s| {
        for worker in 0..8 {
            let rounds = &rounds;
            s.spawn(move || rounds(worker));
        }
    });
    let (hits, daemons) = shown();
    println!("{hits} times while the daemon held the lock, {daemons} daemons");
    assert!(enough(), "{hits} hits, {daemons} daemons");
}

/// After an upgrade the new qrun meets the daemon of the old one, with a job of another agent in it.
/// It uses that daemon like its own, and the job ends as if nothing had happened.
#[test]
fn a_command_uses_the_daemon_of_another_build_and_leaves_it_alone() {
    let e = Env::new("build");
    let old = |args: &[&str]| {
        let mut c = Command::new(e.home.join("other/qrun"));
        for (key, value) in e.command().get_envs() {
            c.env(key, value.unwrap());
        }
        c.args(args);
        c
    };
    e.other_build();
    let o = old(&["status"]).output().unwrap();
    assert_eq!(o.status.code(), Some(0), "{}", err(&o));
    let pid = e.daemon_pid().unwrap();
    assert!(process(&pid).unwrap().contains("other/qrun daemon"));
    let go = e.home.join("go");
    let script = format!(
        "until [ -e '{}' ]; do sleep 0.1; done; exit 7",
        go.display()
    );
    let theirs = Background::start(old(&["run", "-g", "other", "--", "sh", "-c", &script]));
    let running = || out(&e.qrun(&["status", "--json"])).contains("\"running\"");
    assert!(within_10s(running), "their job does not run");

    let o = e.run(&[], &["echo", "mine"]);
    assert_eq!(o.status.code(), Some(0), "{}{}", out(&o), err(&o));
    let id = e.submit("test", "sleep 60");
    for args in [["log", &id], ["cancel", &id]] {
        let o = e.qrun(&args);
        assert_eq!(o.status.code(), Some(0), "{args:?}: {}", err(&o));
    }
    assert_eq!(e.daemon_pid(), Some(pid.clone()));
    std::fs::write(go, "").unwrap();
    let o = theirs.output();
    assert_eq!(o.status.code(), Some(7), "{}{}", out(&o), err(&o));
    assert_eq!(e.daemon_pid(), Some(pid));
}

/// A daemon whose greeting names a version of pueue that this qrun does not know gets no request.
#[test]
fn a_daemon_with_an_unknown_version_is_told_nothing() {
    let e = Env::new("greet");
    assert_eq!(e.qrun(&["status"]).status.code(), Some(0));
    let pid = e.daemon_pid();
    let more = e.greet_with("99.0.0");
    for args in [
        &["run", "--", "true"][..],
        &["submit", "--", "true"],
        &["status"],
        &["wait", "0"],
        &["log", "0"],
        &["cancel", "0"],
    ] {
        let o = e.qrun(args);
        assert_one_error_line(&o, 125);
        for part in [
            "another qrun version",
            "99.0.0",
            "ends by itself 10 minutes after",
        ] {
            assert!(err(&o).contains(part), "{args:?}: {}", err(&o));
        }
    }
    let (greeted, more) = *more.lock().unwrap();
    assert!(greeted >= 6, "{greeted} connections");
    assert_eq!(more, 0, "bytes after the greeting");
    assert_eq!(e.daemon_pid(), pid);
}

/// What the tests of launching the daemon need on each system.
impl Env {
    /// `qrun ARGS` started by another program, such as `nice -n 5`.
    fn qrun_under(&self, program: &[&str], args: &[&str]) -> Output {
        let qrun = self.command();
        let mut c = Command::new(program[0]);
        c.args(&program[1..]).arg(qrun.get_program()).args(args);
        for (key, value) in qrun.get_envs() {
            c.env(key, value.unwrap());
        }
        // When the tests run in a job of the queue, qrun would take its lock to look for that job.
        c.env_remove("QRUN_HOLDERS").output_in_time()
    }

    /// A job from an ordinary caller, which has to end well. Returns its report.
    fn job(&self, script: &str) -> String {
        let o = self.run(&[], &["sh", "-c", script]);
        assert_eq!(o.status.code(), Some(0), "{}{}", out(&o), err(&o));
        out(&o)
    }
}

/// The operating system launches the daemon, outside the sandbox and the priority of the caller.
#[cfg(target_os = "macos")]
mod launchd {
    use super::*;

    fn launchctl(args: &[&str]) -> Output {
        Command::new("launchctl").args(args).output().unwrap()
    }

    impl Env {
        /// What launchd calls this test's daemon, in each of the two domains of the user.
        fn targets(&self) -> [String; 2] {
            let uid = out(&Command::new("id").arg("-u").output().unwrap());
            let label = qrun::launch::label(&self.home.join("daemon"));
            ["gui", "user"].map(|domain| format!("{domain}/{}/{label}", uid.trim()))
        }

        fn loaded(&self) -> Vec<String> {
            let mut targets = self.targets().to_vec();
            // Loaded only to see whether launchd takes a definition, and never left there.
            targets.extend(self.targets().map(|t| t + ".trial"));
            targets.retain(|t| launchctl(&["print", t]).status.success());
            targets
        }

        /// Unload this test's jobs and return those that are still there.
        pub(super) fn unload_jobs(&self) -> Vec<String> {
            for t in self.loaded() {
                let _ = qrun::launch::unload(&t);
            }
            within_10s(|| self.loaded().is_empty());
            self.loaded()
        }
    }

    #[test]
    fn a_job_has_full_priority_whatever_started_the_daemon() {
        let e = Env::new("pri");
        let o = e.qrun_under(&["taskpolicy", "-c", "utility"], &["status"]);
        assert_eq!(o.status.code(), Some(0), "{}", err(&o));
        // 31 is the priority of an ordinary process, 20 that of a throttled one.
        let report = e.job("echo \"[$(ps -o pri= -p $$ | tr -d ' ')]\"");
        assert!(report.contains("[31]\n"), "{report}");
    }

    #[test]
    fn a_job_has_usual_limits_whatever_started_the_daemon() {
        let e = Env::new("limits");
        let script = "trap '' QUIT; umask 077; ulimit -n 300; exec nice -n 5 \"$@\"";
        let o = e.qrun_under(&["sh", "-c", script, "sh"], &["status"]);
        assert_eq!(o.status.code(), Some(0), "{}", err(&o));
        let files = Command::new("sysctl")
            .args(["-n", "kern.maxfilesperproc"])
            .output()
            .unwrap();
        let report = e.job("echo \"[$(umask) $(ps -o ni= -p $$ | tr -d ' ') $(ulimit -n)]\"");
        let expected = format!("[0022 0 {}]\n", out(&files).trim());
        assert!(report.contains(&expected), "{report}");
        let o = e.run(&[], &["sh", "-c", "kill -QUIT $$; echo survived"]);
        assert!(!out(&o).contains("survived"), "{}", out(&o));
    }

    /// A sandbox profile that allows all but `rules`.
    fn sandbox(rules: &str) -> [String; 3] {
        let profile = format!("(version 1)(allow default){rules}");
        ["sandbox-exec".into(), "-p".into(), profile]
    }

    /// False if the tests run inside a sandbox themselves. macOS may refuse to start another one there, and
    /// launchd refuses the daemon.
    fn can_sandbox() -> bool {
        let can = qrun::sandbox::sandboxed() == Some(false);
        if !can {
            eprintln!("not tested: this test runs inside a sandbox itself");
        }
        can
    }

    /// The daemon runs, and the sandbox keeps the command from its socket.
    #[test]
    fn a_blocked_socket_is_no_daemon_that_does_not_run() {
        if !can_sandbox() {
            return;
        }
        let e = Env::new("nosock");
        let id = e.submit("test", "echo done");
        // Killed below while the job still runs, the daemon would leave another result.
        e.wait_for_state(&id, "Done");
        let pid = e.daemon_pid().unwrap();
        let profile = sandbox("(deny network-outbound (remote unix-socket))");
        let profile = profile.each_ref().map(String::as_str);
        let mark = e.home.join("ran");
        let job = ["run", "-g", "test", "--", "touch", mark.to_str().unwrap()];
        let submit = [
            "submit",
            "-g",
            "test",
            "--",
            "touch",
            mark.to_str().unwrap(),
        ];
        for args in [
            &["status"][..],
            &["wait", &id],
            &["log", &id],
            &["cancel", &id],
            &job,
            &submit,
        ] {
            let start = Instant::now();
            let o = e.qrun_under(&profile, args);
            assert_blames_the_sandbox(&o, "cannot connect to ");
            assert!(
                start.elapsed() < Duration::from_secs(5),
                "{args:?}: it waited"
            );
        }
        // Nor is another one started once that one has ended and left its socket behind.
        signal(&pid, "-KILL");
        assert!(within_10s(|| process(&pid).is_none()), "still running");
        assert_blames_the_sandbox(&e.qrun_under(&profile, &["status"]), "cannot connect to ");
        assert_eq!(e.daemon_pid(), None);
        // Outside the sandbox it is a dead daemon.
        let o = e.qrun(&["wait", &id]);
        assert_eq!(o.status.code(), Some(0), "{}", err(&o));
        assert!(!mark.exists(), "a job ran");
        // Now that its result is saved, nobody needs the daemon for it.
        for args in [["wait", &id], ["log", &id]] {
            let o = e.qrun_under(&profile, &args);
            assert_eq!(o.status.code(), Some(0), "{}", err(&o));
        }
    }

    /// The socket can be reached, but a file or a folder of qrun cannot be written to.
    #[test]
    fn files_closed_by_a_sandbox_are_said_before_a_job_is_queued() {
        if !can_sandbox() {
            return;
        }
        let e = Env::new("nofile");
        e.job("true");
        let collected = e.last_id();
        let running = e.submit("test", "sleep 20");
        let home = e.home.canonicalize().unwrap();
        let mark = std::env::temp_dir().join(format!("q-nofile-ran-{}", std::process::id()));
        let job = ["run", "-g", "test", "--", "touch", mark.to_str().unwrap()];
        for (closed, reason) in [
            ("", "cannot lock "),
            ("lock", "cannot lock "),
            ("logs", "cannot write to "),
            ("daemon", "cannot write to "),
        ] {
            let path = home.join(closed);
            let profile = sandbox(&format!(
                "(deny file-write* (subpath \"{}\"))",
                path.display()
            ));
            let profile = profile.each_ref().map(String::as_str);
            assert_blames_the_sandbox(&e.qrun_under(&profile, &job), reason);
            // It needs none of them.
            let o = e.qrun_under(&profile, &["status"]);
            assert_eq!(o.status.code(), Some(0), "{closed}: {}", err(&o));
            // A `wait` needs two of them, once the job has ended. It says so before.
            if closed != "daemon" {
                let start = Instant::now();
                let o = e.qrun_under(&profile, &["wait", &running]);
                assert_blames_the_sandbox(&o, reason);
                assert!(start.elapsed() < Duration::from_secs(5), "it waited");
            }
            let o = e.qrun_under(&profile, &["wait", &collected]);
            assert_eq!(o.status.code(), Some(0), "{closed}: {}", err(&o));
        }
        assert!(!mark.exists(), "a job ran");
    }

    /// The number of a task is written into the file that is there.
    #[test]
    fn a_command_that_may_create_no_file_beside_the_queue_can_queue() {
        if !can_sandbox() {
            return;
        }
        let e = Env::new("nonew");
        e.job("true");
        let daemon = e.daemon_file("").canonicalize().unwrap();
        let profile = sandbox(&format!(
            "(deny file-write-create file-write-unlink (subpath \"{}\"))",
            daemon.display()
        ));
        let profile = profile.each_ref().map(String::as_str);
        let o = e.qrun_under(&profile, &["submit", "-g", "test", "--", "true"]);
        assert_eq!(o.status.code(), Some(0), "{}", err(&o));
        assert_eq!(out(&o), "1\n");
    }

    /// Neither an ordinary caller nor one in a sandbox that allows it blames a sandbox for the mode of a
    /// file, and a file that is locked in the Finder gives the error that a sandbox gives.
    #[test]
    fn a_file_that_is_closed_to_everybody_is_no_sandbox() {
        let e = Env::new("locked");
        let lock = e.home.join("lock");
        std::fs::write(&lock, "").unwrap();
        let plain = |o: &Output, reason: &str| {
            assert_one_error_line(o, 125);
            assert!(
                err(o).contains("cannot lock ") && err(o).contains(reason),
                "{}",
                err(o)
            );
            assert!(!err(o).contains("sandbox"), "{}", err(o));
            // The config can be read, so nothing is said of it.
            let cure = "; give this user access, or set QRUN_HOME to a folder where it can write: that is a queue of its own\n";
            assert!(err(o).ends_with(cure), "{}", err(o));
        };
        std::fs::set_permissions(&lock, PermissionsExt::from_mode(0o400)).unwrap();
        plain(&e.qrun(&["run", "--", "true"]), "Permission denied");
        // Inside a sandbox the second half would blame that.
        if !can_sandbox() {
            return;
        }
        let profile = sandbox("");
        let profile = profile.each_ref().map(String::as_str);
        plain(
            &e.qrun_under(&profile, &["run", "--", "true"]),
            "Permission denied",
        );
        std::fs::set_permissions(&lock, PermissionsExt::from_mode(0o600)).unwrap();
        let chflags = |flag| {
            Command::new("chflags")
                .arg(flag)
                .arg(&lock)
                .status()
                .unwrap()
        };
        assert!(chflags("uchg").success());
        let o = e.qrun(&["run", "--", "true"]);
        assert!(chflags("nouchg").success());
        plain(&o, "Operation not permitted");
    }

    #[test]
    fn a_job_is_outside_the_sandbox_that_started_the_daemon() {
        let e = Env::new("sbox");
        let dir = e.home.canonicalize().unwrap().join("closed");
        std::fs::create_dir(&dir).unwrap();
        let dir = dir.to_str().unwrap();
        // launchd takes a definition from a sandboxed caller only with `job-creation`.
        let profile = sandbox(&format!(
            "(allow job-creation)(deny file-write* (subpath \"{dir}\"))"
        ));
        let profile = profile.each_ref().map(String::as_str);
        let touch = Command::new(profile[0])
            .args(&profile[1..])
            .args(["touch", &format!("{dir}/a")])
            .output()
            .unwrap();
        assert!(!touch.status.success(), "the sandbox is open");
        assert_eq!(e.daemon_pid(), None);
        let o = e.qrun_under(&profile, &["status"]);
        assert_eq!(o.status.code(), Some(0), "{}", err(&o));
        e.job(&format!("touch '{dir}/b'"));
        assert!(Path::new(dir).join("b").exists());
    }

    #[test]
    fn a_sandboxed_command_starts_only_a_daemon_that_launchd_knows() {
        let e = Env::new("refuse");
        let profile = sandbox("");
        let profile = profile.each_ref().map(String::as_str);
        let o = e.qrun_under(&profile, &["status"]);
        assert_one_error_line(&o, 125);
        assert_blames_the_sandbox(&o, "launchd refuses");
        assert_eq!(e.daemon_pid(), None);
        assert!(!e.daemon_file("daemon.lock").exists(), "a daemon ran");
        assert_eq!(e.loaded(), [""; 0]);

        assert_eq!(e.qrun(&["status"]).status.code(), Some(0));
        e.stop_daemon();
        let o = e.qrun_under(&profile, &["status"]);
        assert_eq!(o.status.code(), Some(0), "{}", err(&o));
        assert!(e.daemon_pid().is_some());
    }

    /// Another path of the binary uses the running daemon as it is, and replaces the definition of
    /// one that has ended.
    #[test]
    fn only_a_daemon_that_has_ended_is_replaced() {
        let e = Env::new("other");
        let other = e.home.join("qrun");
        std::fs::copy(env!("CARGO_BIN_EXE_qrun"), &other).unwrap();
        let other = other.to_str().unwrap();
        let qrun = |args: &[&str]| {
            let mut c = Command::new(other);
            for (key, value) in e.command().get_envs() {
                c.env(key, value.unwrap());
            }
            let o = c.args(args).output_in_time();
            assert_eq!(o.status.code(), Some(0), "{}", err(&o));
        };
        let command = || process(&e.daemon_pid().unwrap()).unwrap();
        assert_eq!(e.qrun(&["status"]).status.code(), Some(0));
        let first = e.daemon_pid();
        qrun(&["status"]);
        // A daemon that was told to end is still there for a moment, but it runs no job any more.
        qrun(&["run", "--", "true"]);
        assert_eq!(e.daemon_pid(), first);
        assert!(!command().contains(other), "{}", command());
        e.stop_daemon();
        qrun(&["status"]);
        assert!(command().contains(other), "{}", command());
        assert_eq!(e.loaded().len(), 1);
    }

    /// A caller inside a sandbox may unload a definition but not load one. So one that comes by
    /// another path of the binary must not take away the definition that others there can start.
    #[test]
    fn a_refused_definition_leaves_the_old_one_usable() {
        let e = Env::new("keep");
        let other = e.other_build();
        assert_eq!(e.qrun(&["status"]).status.code(), Some(0));
        e.stop_daemon();
        let plist = || std::fs::read_to_string(e.daemon_file("launchd.plist")).unwrap();
        let before = plist();
        let profile = sandbox("");
        let profile = profile.each_ref().map(String::as_str);

        let mut c = Command::new(profile[0]);
        c.args(&profile[1..]).arg(&other).arg("status");
        for (key, value) in e.command().get_envs() {
            c.env(key, value.unwrap());
        }
        let o = c.output().unwrap();
        assert_one_error_line(&o, 125);
        assert!(err(&o).contains("launchd refuses"), "{}", err(&o));
        assert_eq!(plist(), before);
        assert_eq!(e.loaded().len(), 1);

        let o = e.qrun_under(&profile, &["status"]);
        assert_eq!(o.status.code(), Some(0), "{}", err(&o));
        assert!(e.daemon_pid().is_some());
    }

    const OUTSIDE: &str = "qrun: jobs cannot use your login session ";

    impl Env {
        /// Start the daemon in the domain that qrun takes while nobody is logged in graphically. It looks at its queue
        /// each second then, and would end after a minute by itself. False if that domain is the right one here.
        fn start_outside(&self) -> bool {
            self.start_outside_with_looks_each(1)
        }

        /// The same with another number of seconds between two looks.
        fn start_outside_with_looks_each(&self, secs: u32) -> bool {
            if !qrun::launch::is_logged_in() {
                eprintln!("not tested: nobody is logged in graphically");
                return false;
            }
            self.idle_limit(secs * 60_000);
            assert_eq!(self.qrun(&["status"]).status.code(), Some(0));
            self.stop_daemon();
            assert_eq!(self.unload_jobs(), [""; 0]);
            let [_, target] = self.targets();
            let (domain, _) = target.rsplit_once('/').unwrap();
            let file = self.daemon_file("launchd.plist");
            let o = launchctl(&["bootstrap", domain, file.to_str().unwrap()]);
            assert!(o.status.success(), "{}", err(&o));
            assert!(within_10s(|| self.daemon_pid().is_some()), "no daemon");
            assert_eq!(self.loaded(), [target]);
            true
        }

        /// The kind of session that a job runs in, and what `run` says on stderr. `program` runs the command.
        fn session_of_a_job(&self, program: &[&str]) -> (String, String) {
            let args = ["run", "-g", "test", "--", "launchctl", "managername"];
            let o = match program {
                [] => self.qrun(&args),
                _ => self.qrun_under(program, &args),
            };
            assert_eq!(o.status.code(), Some(0), "{}{}", out(&o), err(&o));
            let kind =
                ["Aqua", "Background"].map(|k| out(&o).contains(&format!("{k}\n")).then_some(k));
            (kind.into_iter().flatten().collect(), err(&o))
        }
    }

    /// It does so only once it has no job, running or queued. Nothing is lost, and the next command starts the daemon
    /// inside.
    #[test]
    fn a_daemon_outside_the_login_session_makes_room_for_one_inside() {
        let e = Env::new("outside");
        if !e.start_outside() {
            return;
        }
        let pid = e.daemon_pid().unwrap();
        let go = e.home.join("go");
        let left = e.home.join("left");
        let first = format!(
            "set -m; sleep 60 >/dev/null 2>&1 & echo $! >'{}'; {}; launchctl managername; exit 7",
            left.display(),
            until_there(&go)
        );
        let mut ids = vec![];
        for script in [&first, "echo second"] {
            let o = e.qrun(&["submit", "-g", "test", "--", "sh", "-c", script]);
            assert_eq!(o.status.code(), Some(0), "{}", err(&o));
            assert_eq!(err(&o).matches(OUTSIDE).count(), 1, "{}", err(&o));
            assert!(err(&o).contains(" 20 seconds,"), "{}", err(&o));
            ids.push(out(&o).trim().to_string());
        }
        let left = e.job_group("left");
        // Longer than it takes when it is idle.
        std::thread::sleep(Duration::from_millis(3500));
        assert_eq!(e.daemon_pid(), Some(pid.clone()), "it left its jobs");
        assert_eq!(e.task_state(&ids[1]).as_deref(), Some("Queued"));

        std::fs::write(go, "x").unwrap();
        assert!(within_10s(|| process(&pid).is_none()), "it still runs");
        assert!(e.daemon_ended(), "it did not end as on SIGTERM");
        let (kind, said) = e.session_of_a_job(&[]);
        assert_eq!(kind, "Aqua");
        assert!(!said.contains(OUTSIDE), "{said}");
        assert_eq!(e.loaded(), [e.targets()[0].clone()]);
        e.assert_wait(&ids[0], 7, "Background\n");
        e.assert_wait(&ids[1], 0, "second\n");
        assert_eq!([&ids[0], &ids[1], &e.last_id()], ["0", "1", "2"]);
        assert_eq!(left.processes(), [left.0.as_str()]);
    }

    /// The time without a job begins when the job ends, not at the last look that found it running. Otherwise the daemon
    /// is gone at the first look after a job that spans one, perhaps before whoever waited has its result.
    #[test]
    fn a_daemon_outside_the_login_session_stays_a_while_after_a_long_job() {
        let e = Env::new("outsidelong");
        if !e.start_outside_with_looks_each(2) {
            return;
        }
        let pid = e.daemon_pid().unwrap();
        let go = e.home.join("go");
        let id = e.submit("test", &format!("{}; exit 7", until_there(&go)));
        // So one look has found the job, and the next one comes about a second after its end.
        std::thread::sleep(Duration::from_secs(3));
        assert_eq!(e.daemon_pid(), Some(pid.clone()), "it left its job");
        // Before the end of the job, so a slow machine makes the time only longer.
        let before = Instant::now();
        std::fs::write(go, "x").unwrap();
        assert!(within_10s(|| process(&pid).is_none()), "it still runs");
        let stayed = before.elapsed();
        assert!(stayed >= Duration::from_secs(2), "only {stayed:?}");
        e.assert_wait(&id, 7, "");
    }

    /// A sandbox does not let it load a definition, but start the one that is there. The session is no reason to refuse
    /// a job.
    #[test]
    fn a_sandboxed_command_starts_the_daemon_outside_the_login_session_again() {
        if !can_sandbox() {
            return;
        }
        let e = Env::new("outsidebox");
        if !e.start_outside() {
            return;
        }
        e.stop_daemon();
        let profile = sandbox("");
        let profile = profile.each_ref().map(String::as_str);
        let (kind, said) = e.session_of_a_job(&profile);
        assert_eq!(kind, "Background");
        assert_eq!(said.matches(OUTSIDE).count(), 1, "{said}");
        e.stop_daemon();
        assert_eq!(e.session_of_a_job(&[]).0, "Aqua");
    }

    /// Without the daemon's note on its session, launchd is asked.
    #[test]
    fn the_session_of_an_older_daemon_is_known_too() {
        let e = Env::new("oldinside");
        if !qrun::launch::is_logged_in() {
            return;
        }
        assert_eq!(e.qrun(&["status"]).status.code(), Some(0));
        let note = e.daemon_file("session");
        let inside = format!("{} inside", e.daemon_pid().unwrap());
        assert_eq!(std::fs::read_to_string(&note).unwrap(), inside);
        // That of an earlier daemon.
        std::fs::write(&note, "1 outside").unwrap();
        let (_, said) = e.session_of_a_job(&[]);
        assert!(!said.contains(OUTSIDE), "{said}");
        assert_eq!(std::fs::read_to_string(&note).unwrap(), inside);

        let e = Env::new("oldoutside");
        assert!(e.start_outside());
        std::fs::remove_file(e.daemon_file("session")).unwrap();
        let (kind, said) = e.session_of_a_job(&[]);
        assert_eq!(kind, "Background");
        assert_eq!(said.matches(OUTSIDE).count(), 1, "{said}");
        assert!(said.contains(" 10 minutes,"), "{said}");
    }

    /// A disk image that is mounted on a folder until the test ends.
    struct Image(PathBuf);

    impl Image {
        fn mount(e: &Env) -> Image {
            let (file, on) = (e.home.join("i.dmg"), e.home.join("i"));
            let hdiutil = |args: &[&str], path: &Path| {
                let mut c = Command::new("hdiutil");
                let o = c.args(args).arg(path).output_in_time();
                assert!(o.status.success(), "{args:?}: {}", err(&o));
            };
            hdiutil(
                &[
                    "create",
                    "-size",
                    "10m",
                    "-fs",
                    "APFS",
                    "-volname",
                    "qrun-test",
                ],
                &file,
            );
            let on_text = on.to_str().unwrap();
            hdiutil(
                &[
                    "attach",
                    "-nobrowse",
                    "-owners",
                    "off",
                    "-mountpoint",
                    on_text,
                ],
                &file,
            );
            Image(on)
        }
    }

    impl Drop for Image {
        fn drop(&mut self) {
            let mut c = Command::new("hdiutil");
            let _ = c.args(["detach", "-force"]).arg(&self.0).output();
        }
    }

    #[test]
    fn a_disk_that_ignores_owners_is_named() {
        let e = Env::new("noowner");
        let image = Image::mount(&e);
        let home = image.0.join("q");
        let o = e
            .command()
            .arg("status")
            .env("QRUN_HOME", &home)
            .output_in_time();
        assert_one_error_line(&o, 125);
        let start = "qrun: the daemon is not available: launchd refuses to start the daemon (";
        assert!(err(&o).starts_with(start), "{}", err(&o));
        let end = format!(
            "), because the disk that holds {} ignores who owns a file; set QRUN_HOME to a folder on the startup disk\n",
            home.join("daemon").display()
        );
        assert!(err(&o).ends_with(&end), "{}", err(&o));
    }

    /// The daemon still runs, but its directory is gone, so nobody can reach it. It is left alone,
    /// and the message names its process and the way out.
    #[test]
    fn a_running_daemon_is_never_stopped() {
        let e = Env::new("lost");
        assert_eq!(e.qrun(&["status"]).status.code(), Some(0));
        let pid = e.daemon_pid().unwrap();
        std::fs::remove_dir_all(e.home.join("daemon")).unwrap();
        let o = e.qrun(&["status"]);
        assert_names_the_lost_daemon(&o, &pid);
        assert!(process(&pid).is_some());

        // What the line says to do.
        signal(&pid, "-TERM");
        let o = e.qrun(&["status"]);
        assert_eq!(o.status.code(), Some(0), "{}", err(&o));
        assert!(e.daemon_pid().is_some());
    }

    #[test]
    fn each_home_has_its_own_daemon() {
        let (a, b) = (Env::new("a"), Env::new("b"));
        for e in [&a, &b] {
            assert_eq!(e.qrun(&["status"]).status.code(), Some(0));
        }
        assert!(a.daemon_pid().is_some() && b.daemon_pid().is_some());
        assert_ne!(a.daemon_pid(), b.daemon_pid());
        assert_ne!(a.loaded(), b.loaded());
        // Not a login item, and nothing that lasts beyond a restart.
        let agents = PathBuf::from(std::env::var_os("HOME").unwrap()).join("Library/LaunchAgents");
        for e in [&a, &b] {
            let label = qrun::launch::label(&e.home.join("daemon"));
            assert!(!agents.join(format!("{label}.plist")).exists());
            assert!(e.daemon_file("launchd.plist").exists());
        }
    }
}

/// systemd launches the daemon if a user manager answers. Otherwise it is a detached process. The CI runs
/// these tests in both cases.
#[cfg(target_os = "linux")]
mod linux {
    use super::*;

    /// What a script prints in a unit that has nothing to do with qrun, if a user manager answers.
    fn in_a_unit(script: &str) -> Option<String> {
        let o = Command::new("systemd-run")
            .args(["--user", "--quiet", "--collect", "--pipe", "--wait"])
            // systemd turns `$$` into `$`.
            .args(["sh", "-c", &script.replace('$', "$$")])
            .output()
            .ok()?;
        o.status.success().then(|| out(&o))
    }

    /// Have the kernel answer socket(2) for a Unix socket, or every connect(2), with `error`, as the
    /// sandboxes of AI agents do.
    fn block(c: &mut Command, call: libc::c_long, error: i32) {
        let op = |code: u32, jf, k| libc::sock_filter {
            code: code as u16,
            jt: 0,
            jf,
            k,
        };
        let load = libc::BPF_LD | libc::BPF_W | libc::BPF_ABS;
        let equal = libc::BPF_JMP | libc::BPF_JEQ | libc::BPF_K;
        let ret = libc::BPF_RET | libc::BPF_K;
        let mut filter = if call == libc::SYS_socket {
            // The first argument is at byte 16.
            vec![
                op(load, 0, 0),
                op(equal, 3, call as u32),
                op(load, 0, 16),
                op(equal, 1, libc::AF_UNIX as u32),
            ]
        } else {
            vec![op(load, 0, 0), op(equal, 1, call as u32)]
        };
        filter.push(op(ret, 0, libc::SECCOMP_RET_ERRNO | error as u32));
        filter.push(op(ret, 0, libc::SECCOMP_RET_ALLOW));
        // SAFETY: only system calls, on memory that the closure owns.
        unsafe {
            c.pre_exec(move || {
                let program = libc::sock_fprog {
                    len: filter.len() as u16,
                    filter: filter.as_mut_ptr(),
                };
                let mode = libc::SECCOMP_MODE_FILTER as libc::c_ulong;
                if libc::prctl(libc::PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0) != 0
                    || libc::prctl(libc::PR_SET_SECCOMP, mode, &raw const program) != 0
                {
                    return Err(std::io::Error::last_os_error());
                }
                Ok(())
            });
        }
    }

    #[test]
    fn a_blocked_socket_is_no_daemon_that_does_not_run() {
        let e = Env::new("nosock");
        for _daemon in ["none", "one"] {
            let pid = e.daemon_pid();
            for (call, error) in [
                (libc::SYS_socket, libc::EPERM),
                (libc::SYS_connect, libc::EPERM),
                (libc::SYS_connect, libc::EACCES),
            ] {
                let mut c = e.command();
                c.arg("status");
                block(&mut c, call, error);
                let start = Instant::now();
                assert_blames_the_sandbox(&c.output().unwrap(), "cannot connect to ");
                assert!(start.elapsed() < Duration::from_secs(5), "it waited");
                assert_eq!(e.daemon_pid(), pid);
            }
            assert_eq!(e.qrun(&["status"]).status.code(), Some(0));
        }
    }

    /// In front of a command: see `NO_RUNTIME_DIR`.
    const WITHOUT_MANAGER: [&str; 4] = [
        "env",
        "-u",
        "DBUS_SESSION_BUS_ADDRESS",
        "XDG_RUNTIME_DIR=/nonexistent",
    ];

    const DEADLY: [&str; 2] = ["--die-with-parent", "--unshare-pid"];

    /// A `command` in a process that looks like bubblewrap with two `options`, without a user manager. As
    /// there, the kernel ends the command with that process.
    fn bwrap<'a>(options: [&'a str; 2], command: &[&'a str]) -> Vec<&'a str> {
        let bash =
            r#"exec -a bwrap bash -c 'shift 3; setpriv --pdeathsig KILL "$@"; exit $?' bash "$@""#;
        let mut program = WITHOUT_MANAGER.to_vec();
        program.extend(["bash", "-c", bash, "bash"]);
        program.extend(options);
        program.push("--");
        program.extend(command);
        program
    }

    /// bubblewrap itself is not on every machine. With it, this was tried by hand.
    #[test]
    fn no_daemon_is_started_in_a_sandbox_that_would_kill_it() {
        let e = Env::new("bwrap");
        let deadly = bwrap(DEADLY, &[]);
        for args in [
            &["status"][..],
            &["submit", "--", "true"],
            &["run", "--", "true"],
            &["wait", "0"],
            &["log", "0"],
            &["cancel", "0"],
        ] {
            let o = e.qrun_under(&deadly, args);
            assert_blames_the_sandbox(&o, "would be killed when this command ends");
            assert_eq!(e.daemon_pid(), None);
        }
        // This one waits for what is left in it.
        let waits = bwrap(["--new-session", "--unshare-pid"], &[]);
        let o = e.qrun_under(&waits, &["status"]);
        assert_eq!((o.status.code(), err(&o)), (Some(0), String::new()));
        let pid = e.daemon_pid().expect("a running daemon");
        let o = e.qrun_under(&deadly, &["run", "-g", "test", "--", "echo", "hi"]);
        assert_eq!(o.status.code(), Some(0), "{}", err(&o));
        assert_eq!(e.daemon_pid(), Some(pid));
    }

    #[test]
    fn a_session_in_a_sandbox_starts_a_daemon_and_says_that_it_ends_with_it() {
        let e = Env::new("session");
        // `$0` is qrun.
        let script = r#"
            "$0" run -g test -- echo first && id=$("$0" submit -g test -- echo second) &&
            "$0" wait "$id"; exit $?"#;
        let o = e.qrun_under(&bwrap(DEADLY, &["bash", "-c", script]), &[]);
        assert_eq!(o.status.code(), Some(0), "{}", err(&o));
        assert!(out(&o).contains("first\n"), "{}", out(&o));
        assert!(out(&o).contains("second\n"), "{}", out(&o));
        // Only by the command that started the daemon.
        let text = err(&o);
        let said: Vec<_> = text.lines().filter(|l| l.contains("sandbox")).collect();
        assert_eq!(said.len(), 1, "{text}");
        let start = "qrun: the daemon runs inside this sandbox, and is killed with its jobs when";
        assert!(said[0].starts_with(start), "{text}");
        assert!(e.daemon_pid().is_some());
    }

    /// What makes a command process 1 of a PID namespace, without a user manager. `None` if this user may not.
    fn as_process_1() -> Option<Vec<&'static str>> {
        let unshare = ["unshare", "--user", "--map-root-user", "--pid", "--fork"];
        let mut c = Command::new(unshare[0]);
        c.args(&unshare[1..]).arg("true");
        if !c.output().is_ok_and(|o| o.status.success()) {
            eprintln!("not tested: this user may not make a PID namespace");
            return None;
        }
        let mut first = WITHOUT_MANAGER.to_vec();
        first.extend(unshare);
        Some(first)
    }

    /// The kernel keeps such a signal from process 1, and would end the job with it.
    #[test]
    fn a_run_that_is_process_1_is_not_stopped() {
        let Some(first) = as_process_1() else {
            return;
        };
        let e = Env::new("stop-1");
        // The pause is for `run` to begin its wait. Without it this shows less, and does not fail.
        let script = "sleep 0.5; kill -TERM 1; kill -INT 1; kill -HUP 1; echo hi; exit 3";
        let o = e.qrun_under(&first, &["run", "-g", "test", "--", "sh", "-c", script]);
        assert_eq!(o.status.code(), Some(3), "{}", err(&o));
        assert!(out(&o).contains("\nhi\n"), "{}", out(&o));
        assert_eq!(err(&o), "qrun: queued task 0 in group test\n");
    }

    /// As in a container that has the folder of qrun from outside: the same number means another process there.
    #[test]
    fn a_wait_in_another_pid_namespace_is_seen() {
        let Some(mut first) = as_process_1() else {
            return;
        };
        let e = Env::new("mark-ns");
        let (run, _) = e.noted_run("sleep 60");
        run.stop(KILL);
        assert_eq!(e.marked(), ["0"]);
        // It ends with `unshare`.
        first.push("--kill-child");
        let mut c = Command::new(first[0]);
        c.args(&first[1..]).args([QRUN, "wait", "0"]);
        c.env("QRUN_HOME", &e.home).env("GEMINI_CLI", "0");
        c.env("QRUN_CONFIG", e.home.join("config.toml"));
        let wait = Background::start(c);
        e.until_marked(&[]);
        wait.stop(KILL);
        e.until_marked(&["0"]);
    }

    /// As with `docker run IMAGE qrun ...`: the kernel ends everything in there with process 1.
    #[test]
    fn a_submit_that_would_take_the_daemon_with_it_is_refused() {
        let Some(first) = as_process_1() else {
            return;
        };
        let e = Env::new("process-1");
        let submit = ["submit", "-g", "test", "--", "echo", "hi"];

        let o = e.qrun_under(&first, &submit);
        assert_one_error_line(&o, 125);
        assert!(err(&o).contains("use qrun run, which"), "{}", err(&o));
        assert_eq!(e.daemon_pid(), None);

        let run = ["run", "-g", "test", "--", "sh", "-c", "echo hi; exit 3"];
        let o = e.qrun_under(&first, &run);
        assert_eq!(o.status.code(), Some(3), "{}", err(&o));
        assert!(out(&o).contains("hi\n"), "{}", out(&o));
        assert_eq!(err(&o).lines().count(), 1, "{}", err(&o));

        // A shell is process 1. `$0` is qrun.
        let script = r#"id=$("$0" submit -g test -- sh -c 'exit 4') && "$0" wait "$id"; exit $?"#;
        let mut shell = first.clone();
        shell.extend(["sh", "-c", script]);
        let o = e.qrun_under(&shell, &[]);
        assert_eq!(o.status.code(), Some(4), "{}", err(&o));
        assert_eq!(err(&o).lines().count(), 1, "{}", err(&o));

        // A daemon outside goes on, and is used.
        let o = detaching(&e, &["status"]).output().unwrap();
        assert_eq!(o.status.code(), Some(0), "{}", err(&o));
        let pid = e.daemon_pid().expect("a running daemon");
        let o = e.qrun_under(&first, &submit);
        assert_eq!(o.status.code(), Some(0), "{}", err(&o));
        let o = e.qrun(&["wait", out(&o).trim()]);
        assert_eq!(o.status.code(), Some(0), "{}", err(&o));
        assert!(out(&o).contains("hi\n"), "{}", out(&o));
        assert_eq!(e.daemon_pid(), Some(pid));
    }

    #[test]
    fn a_collected_job_needs_no_daemon() {
        let e = Env::new("collected");
        let id = e.submit("test", "echo kept; exit 3");
        assert_eq!(e.qrun(&["wait", &id]).status.code(), Some(3));
        let unread = e.submit("test", "true");
        e.wait_for_state(&unread, "Done");
        // What `log` leaves for it is no result.
        assert_eq!(e.qrun(&["log", &unread]).status.code(), Some(0));
        let running = e.submit("test", "sleep 20");
        let cancelled = e.submit("test", "true");
        assert_eq!(e.qrun(&["cancel", &cancelled]).status.code(), Some(0));
        e.stop_daemon();
        let deadly = bwrap(DEADLY, &[]);
        let line = format!("qrun: saved result of task {id}, created ");

        let o = e.qrun_under(&deadly, &["wait", &id]);
        assert_eq!((o.status.code(), err(&o)), (Some(3), String::new()));
        assert!(out(&o).starts_with(&line), "{}", out(&o));
        assert!(out(&o).contains("kept\n"), "{}", out(&o));
        let o = e.qrun_under(&deadly, &["log", &id, "--print"]);
        assert_eq!((o.status.code(), err(&o)), (Some(0), String::new()));
        assert!(out(&o).starts_with(&line), "{}", out(&o));
        assert!(out(&o).ends_with("kept\n"), "{}", out(&o));
        let o = e.qrun_under(&deadly, &["log", &id]);
        assert_eq!(o.status.code(), Some(0), "{}", err(&o));
        assert!(Path::new(out(&o).trim()).exists(), "{}", out(&o));

        // Only the daemon knows these, and whether a task that is saved as cancelled was removed.
        for args in [
            &["wait", &unread][..],
            &["log", &unread],
            &["wait", &running],
            &["wait", &cancelled],
            &["status"],
        ] {
            let o = e.qrun_under(&deadly, args);
            assert_blames_the_sandbox(&o, "would be killed when this command ends");
        }
        assert_eq!(e.daemon_pid(), None);
    }

    /// Linux lets nobody open somebody else's file in such a folder in a way that could create it, not even
    /// root, and access(2) does not say so. Only root can make this case, so elsewhere nothing is tested.
    #[test]
    fn a_lock_of_somebody_else_in_a_sticky_folder_is_no_sandbox() {
        let protected = std::fs::read_to_string("/proc/sys/fs/protected_regular");
        // SAFETY: geteuid has no preconditions.
        let root = unsafe { libc::geteuid() } == 0;
        if !root || protected.is_ok_and(|p| p.trim() == "0") {
            eprintln!("not tested: not root, or fs.protected_regular is off");
            return;
        }
        let e = Env::new("sticky");
        std::fs::set_permissions(&e.home, PermissionsExt::from_mode(0o1777)).unwrap();
        let lock = e.home.join("lock");
        std::fs::write(&lock, "").unwrap();
        std::os::unix::fs::chown(&lock, Some(65534), Some(65534)).unwrap();
        let o = e.run(&[], &["true"]);
        assert_eq!(o.status.code(), Some(0), "{}", err(&o));
    }

    /// `qrun ARGS` where no user manager answers, so that the daemon is a detached process.
    fn detaching(e: &Env, args: &[&str]) -> Command {
        let mut c = e.command();
        c.envs([NO_RUNTIME_DIR])
            .env_remove("DBUS_SESSION_BUS_ADDRESS")
            .args(args);
        c
    }

    /// The process ids and states of all descendants of a process.
    fn descendants(pid: u32) -> Vec<(String, String)> {
        let o = Command::new("ps")
            .args(["-eo", "ppid=,pid=,stat="])
            .output()
            .unwrap();
        let all = out(&o);
        let all: Vec<Vec<&str>> = all
            .lines()
            .map(|l| l.split_whitespace().collect())
            .collect();
        let mut parents = vec![pid.to_string()];
        let mut found = vec![];
        while let Some(parent) = parents.pop() {
            for p in all.iter().filter(|p| p[0] == parent) {
                parents.push(p[1].into());
                found.push((p[1].into(), p[2].into()));
            }
        }
        found
    }

    /// What Claude Code and Gemini CLI do to a command that they stop. Fails if the daemon is below it, or
    /// a zombie.
    fn end_with_descendants(command: Background, daemon: &str) {
        let ends = end_all(command);
        assert!(!ends.iter().any(|(pid, _)| pid == daemon), "{ends:?}");
        assert!(!ends.iter().any(|(_, s)| s.starts_with('Z')), "{ends:?}");
    }

    /// Returns what has been ended.
    fn end_all(mut command: Background) -> Vec<(String, String)> {
        let c = command.0.as_mut().unwrap();
        let mut ends = vec![(c.id().to_string(), String::new())];
        ends.extend(descendants(c.id()));
        for name in ["-TERM", "-KILL"] {
            for (pid, _) in &ends {
                // Some have ended by now.
                let _ = Command::new("kill")
                    .args([name, pid])
                    .stderr(Stdio::null())
                    .status();
            }
            std::thread::sleep(Duration::from_millis(200));
        }
        assert!(!c.wait().unwrap().success());
        ends
    }

    /// Only here the daemon is below the command, and ends with it. It starts for as long as the file that it writes its
    /// config to is a pipe that nobody reads.
    #[test]
    fn a_command_that_is_ended_while_the_daemon_starts_is_no_matter_for_the_next_one() {
        let e = Env::new("starting");
        std::fs::create_dir(e.home.join("daemon")).unwrap();
        let config = e.daemon_file("pueue.yml");
        make_pipe(&config);
        let command = Background::start(detaching(&e, &["status"]));
        let mut daemon = String::new();
        let starts = within_10s(|| {
            daemon = std::fs::read_to_string(e.daemon_file("daemon.lock")).unwrap_or_default();
            !daemon.is_empty()
        });
        assert!(starts, "no daemon");
        let ends = end_all(command);
        assert!(ends.iter().any(|(pid, _)| *pid == daemon), "{ends:?}");
        assert!(process(&daemon).is_none(), "it goes on");
        std::fs::remove_file(&config).unwrap();
        let o = detaching(&e, &["status"]).output().unwrap();
        assert_eq!((o.status.code(), err(&o)), (Some(0), String::new()));
        assert!(e.daemon_pid().is_some());
    }

    #[test]
    fn a_harness_that_ends_a_command_with_all_its_descendants_ends_no_job() {
        let e = Env::new("harness");
        let run = ["run", "-g", "test", "--", "sh", "-c", "sleep 3; exit 4"];
        let run = Background::start(detaching(&e, &run));
        assert!(within_10s(|| e.daemon_pid().is_some()), "no daemon");
        let second = e.submit("other", "sleep 3; exit 5");
        let first = (second.parse::<u64>().unwrap() - 1).to_string();
        e.wait_for_state(&second, "Running");
        let daemon = e.daemon_pid().unwrap();
        end_with_descendants(run, &daemon);
        assert_eq!(e.daemon_pid(), Some(daemon.clone()));
        assert_eq!(e.qrun(&["wait", &first]).status.code(), Some(4));
        assert_eq!(e.qrun(&["wait", &second]).status.code(), Some(5));

        // A `wait` that is blocked when the daemon goes away starts the next one.
        e.submit("test", "sleep 60");
        let queued = e.submit("test", "sleep 3; exit 6");
        let wait = Background::start(detaching(&e, &["wait", &queued]));
        std::thread::sleep(Duration::from_millis(500));
        signal(&daemon, "-KILL");
        let again = || e.daemon_pid().is_some_and(|pid| pid != daemon);
        assert!(within_10s(again), "no new daemon");
        e.wait_for_state(&queued, "Running");
        let daemon = e.daemon_pid().unwrap();
        end_with_descendants(wait, &daemon);
        assert_eq!(e.daemon_pid(), Some(daemon));
        assert_eq!(e.qrun(&["wait", &queued]).status.code(), Some(6));
    }

    /// Has the program at a path of its own, `bin/NAME` in the folder of the test. Not written by this process,
    /// because a file that it has open for writing could not be run.
    fn install(e: &Env, name: &str) -> PathBuf {
        let bin = e.home.join("bin");
        std::fs::create_dir_all(&bin).unwrap();
        let (new, program) = (bin.join("new"), bin.join(name));
        let copy = Command::new("cp")
            .arg(env!("CARGO_BIN_EXE_qrun"))
            .arg(&new)
            .status();
        assert!(copy.unwrap().success());
        std::fs::rename(new, &program).unwrap();
        program
    }

    /// The same command with another program.
    fn by(program: &Path, c: &Command) -> Command {
        let mut other = Command::new(program);
        other.args(c.get_args());
        for (key, value) in c.get_envs() {
            match value {
                Some(value) => other.env(key, value),
                None => other.env_remove(key),
            };
        }
        other
    }

    /// `run` by `program` beside the test, once its task is queued, and the id of the task.
    fn run_by(e: &Env, program: &Path, with_manager: bool, script: &str) -> (Background, String) {
        let args = ["run", "-g", "test", "--", "sh", "-c", script];
        let mut run = Background::start(if with_manager {
            by(program, e.command().args(args))
        } else {
            by(program, &detaching(e, &args))
        });
        let note = first_note(&mut run);
        let id = note.strip_prefix("qrun: queued task ").expect(&note);
        (run, id.split(' ').next().unwrap().to_string())
    }

    /// The daemon dies after an upgrade, and only commands from before the upgrade are there to start the next one.
    /// `with_manager` is as in `status`.
    #[test]
    fn a_wait_from_before_an_upgrade_starts_the_new_program() {
        for (name, with_manager) in [
            ("qrun", true),
            ("qrun", false),
            // What the system adds to the path of a file that is gone can also be the end of a name.
            ("qrun- (deleted)", false),
        ] {
            let e = Env::new("upgrade");
            let program = install(&e, name);
            let (first, id) = run_by(&e, &program, with_manager, "sleep 60");
            e.wait_for_state(&id, "Running");
            let (second, _) = run_by(&e, &program, with_manager, "sleep 1; echo second");
            let daemon = e.daemon_pid().unwrap();
            install(&e, name);
            signal(&daemon, "-KILL");

            let o = first.output();
            assert_eq!(o.status.code(), Some(137), "{}{}", out(&o), err(&o));
            let pid = e.daemon_pid().expect("a new daemon");
            let runs = std::fs::read_link(format!("/proc/{pid}/exe")).unwrap();
            assert_eq!(runs, program);
            let o = second.output();
            assert_eq!(o.status.code(), Some(0), "{}{}", out(&o), err(&o));
            assert!(out(&o).contains("second\n"), "{}", out(&o));
        }
    }

    /// Nothing is started as a daemon that is not qrun, and the job stays in the queue.
    #[test]
    fn a_wait_whose_program_is_gone_says_so() {
        let e = Env::new("gone");
        let asked = e.home.join("asked");
        let script =
            |rest: &str| format!("#!/bin/sh\necho \"$@\" >>'{}'\n{rest}\n", asked.display());
        let other = script("echo another program");
        let hangs = script("exec sleep 60");
        for (file, reason) in [
            (None, "No such file or directory"),
            (Some(""), "Permission denied"),
            (Some(&other[..]), "does not answer as qrun"),
            (Some(&hangs), "does not answer as qrun"),
        ] {
            let program = install(&e, "qrun");
            let blocker = e.submit("test", "sleep 60");
            e.wait_for_state(&blocker, "Running");
            let (run, id) = run_by(&e, &program, true, "echo mine");
            let daemon = e.daemon_pid().unwrap();
            std::fs::remove_file(&program).unwrap();
            match file {
                None => {}
                Some("") => std::fs::create_dir(&program).unwrap(),
                Some(text) => {
                    // A shell writes it, for the same reason as in `install`.
                    let write = "printf %s \"$1\" >\"$2\" && chmod +x \"$2\"";
                    let mut c = Command::new("sh");
                    c.args(["-c", write, "sh", text]).arg(&program);
                    assert!(c.status().unwrap().success());
                }
            }
            signal(&daemon, "-KILL");

            let o = run.output();
            assert_one_error_line(&o, 125);
            for part in [
                reason,
                program.to_str().unwrap(),
                "since this command began",
            ] {
                assert!(err(&o).contains(part), "{part} is not in {}", err(&o));
            }
            assert!(e.daemon_pid().is_none());
            e.assert_wait(&id, 0, "mine\n");
            e.assert_wait(&blocker, 137, KILLED);
            if file == Some("") {
                std::fs::remove_dir(&program).unwrap();
            }
        }
        let asked = std::fs::read_to_string(asked).unwrap();
        assert_eq!(asked, "--version\n--version\n");
    }

    #[test]
    fn a_detached_daemon_that_ends_without_a_word_is_noticed_at_once() {
        let e = Env::new("at-once");
        std::fs::create_dir_all(e.daemon_file("daemon.lock")).unwrap();
        std::os::unix::fs::symlink("/dev/null", e.daemon_file("daemon.log")).unwrap();
        let start = Instant::now();
        let o = detaching(&e, &["status"]).output().unwrap();
        assert_one_error_line(&o, 125);
        let reason = "not available: it ended at once (exit status: 125)";
        assert!(err(&o).contains(reason), "{}", err(&o));
        assert!(start.elapsed() < Duration::from_secs(5), "it waited");
    }

    fn cgroup(pid: &str) -> String {
        std::fs::read_to_string(format!("/proc/{pid}/cgroup")).unwrap()
    }

    /// The detached daemon takes back what a process can take back: not a nice value and not a hard limit.
    /// The limit on open files stays that of the caller.
    #[test]
    fn a_job_has_usual_limits_whatever_started_the_daemon() {
        let e = Env::new("limits");
        let caller =
            "trap '' QUIT; umask 077; ulimit -n 300; ulimit -S -t 1000; ulimit -f 9000000; \
                      exec nice -n 5 \"$@\"";
        let o = e.qrun_under(&["sh", "-c", caller, "sh"], &["status"]);
        assert_eq!(o.status.code(), Some(0), "{}", err(&o));
        let script = "echo \"[$(umask) $(ps -o ni= -p $$ | tr -d ' ') $(ulimit -n) \
                      $(ulimit -t) $(ulimit -f)]\"";
        let detached = "[0022 5 300 unlimited 9000000]\n";
        let expected = in_a_unit(script).unwrap_or(detached.into());
        let report = e.job(script);
        assert!(report.contains(&expected), "{report}, not {expected}");
        let o = e.run(&[], &["sh", "-c", "kill -QUIT $$; echo survived"]);
        assert!(!out(&o).contains("survived"), "{}", out(&o));
    }

    #[test]
    fn each_home_has_its_own_daemon() {
        let (a, b) = (Env::new("a"), Env::new("b"));
        let pids = [&a, &b].map(|e| {
            assert_eq!(e.qrun(&["status"]).status.code(), Some(0));
            e.daemon_pid().unwrap()
        });
        assert_ne!(pids[0], pids[1]);
        // Each is out of reach of what ends the caller: in a session of its own, and with systemd also
        // in a unit of its own. It works in its own folder, not in that of the caller.
        for (pid, e) in pids.iter().zip([&a, &b]) {
            let o = Command::new("ps")
                .args(["-o", "sid=", "-p", pid])
                .output()
                .unwrap();
            assert_eq!(out(&o).trim(), pid);
            let dir = std::fs::read_link(format!("/proc/{pid}/cwd")).unwrap();
            assert_eq!(dir, e.home.join("daemon").canonicalize().unwrap());
        }
        let [a, b] = pids.each_ref().map(|pid| cgroup(pid));
        let own = cgroup("self");
        if in_a_unit("true").is_some() {
            assert!(a.trim().ends_with(".service"), "{a}");
            assert!(a != b && a != own && b != own, "{a}{b}{own}");
        } else {
            assert_eq!([&a, &b], [&own, &own]);
        }
    }

    /// A system service has neither variable, and systemd kills all that it leaves. A unit of the user's plays it here,
    /// because only root can start the real one, which was tried by hand.
    #[test]
    fn a_service_that_starts_the_daemon_ends_no_job() {
        let lingers = "loginctl show-user $(id -u) --property=Linger | grep -x Linger=yes";
        if in_a_unit(lingers).is_none() {
            eprintln!("not tested: no user manager that goes on without a session");
            return;
        }
        let e = Env::new("service");
        let mut script = "env -u XDG_RUNTIME_DIR -u DBUS_SESSION_BUS_ADDRESS".to_string();
        for (key, value) in e.command().get_envs() {
            let value = value.unwrap().to_str().unwrap();
            script += &format!(" {}='{value}'", key.to_str().unwrap());
        }
        let started = e.home.join("started");
        let started = started.display();
        let job = format!(": >\"{started}\"; sleep 2; env; exit 3");
        script += &format!(" '{}' submit -- sh -c '{job}'", env!("CARGO_BIN_EXE_qrun"));
        // A job that is still queued would survive the end of the daemon.
        script += &format!(
            " && for i in $(seq 100); do [ -e '{started}' ] && exit 0; sleep 0.1; done; exit 1"
        );
        let id = in_a_unit(&script).expect("an id");
        let o = e.qrun(&["wait", id.trim()]);
        assert_eq!(o.status.code(), Some(3), "{}{}", out(&o), err(&o));
        // The daemon has the variable now. The job has what its caller had.
        let o = e.qrun(&["log", "--print", id.trim()]);
        assert!(out(&o).contains("QRUN_HOME="), "{}{}", out(&o), err(&o));
        assert!(!out(&o).contains("XDG_RUNTIME_DIR"), "{}", out(&o));
    }

    /// As a service with `PrivateTmp=yes` has it. Under the user manager the job would not find its folder. The second
    /// `unshare` gives the user back the own number, by which the manager is found.
    #[test]
    fn a_job_whose_folder_only_its_caller_sees_runs_there() {
        let lingers = "loginctl show-user $(id -u) --property=Linger | grep -x Linger=yes";
        if in_a_unit(lingers).is_none() {
            eprintln!("not tested: no user manager that goes on without a session");
            return;
        }
        let e = Env::new("own-files");
        let script = r#"
            folder=$1 user=$2 group=$3; shift 3
            mount -t tmpfs tmpfs "$folder" && cd "$folder" && echo inside >f &&
            exec unshare --user --map-user=$user --map-group=$group "$@""#;
        // SAFETY: both have no preconditions and cannot fail.
        let (user, group) = unsafe { (libc::getuid(), libc::getgid()) };
        let (user, group) = (user.to_string(), group.to_string());
        let mut program = vec!["env", "-u", "XDG_RUNTIME_DIR"];
        program.extend(["-u", "DBUS_SESSION_BUS_ADDRESS"]);
        program.extend(["unshare", "--user", "--map-root-user", "--mount"]);
        let folder = e.folder("own").display().to_string();
        program.extend(["sh", "-c", script, "sh", &folder, &user, &group]);
        let mut may = Command::new(program[0]);
        may.args(&program[1..]).arg("true");
        if !may.output().is_ok_and(|o| o.status.success()) {
            eprintln!("not tested: this user may not make a user and a mount namespace");
            return;
        }
        let o = e.qrun_under(&program, &["run", "--", "cat", "f"]);
        assert_eq!(o.status.code(), Some(0), "{}", err(&o));
        assert!(out(&o).lines().any(|l| l == "inside"), "{}", out(&o));
    }

    /// A daemon that `Env` cannot find any more. It is killed at the end, also when the test fails.
    struct Lost(String);

    impl Lost {
        fn lives(&self) -> bool {
            process(&self.0).is_some_and(|c| c.ends_with("qrun daemon"))
        }
    }

    impl Drop for Lost {
        fn drop(&mut self) {
            if self.lives() {
                let _ = Command::new("kill").args(["-KILL", &self.0]).status();
            }
        }
    }

    /// `with_manager` is no promise that a user manager answers: then this tests the detached process twice.
    fn status(e: &Env, with_manager: bool) -> Command {
        if with_manager {
            let mut c = e.command();
            c.arg("status");
            c
        } else {
            detaching(e, &["status"])
        }
    }

    /// As when a directory service goes down: nobody knows the user any more, but a daemon that was started before that
    /// still knows the home folder. One that was started by `HOME` does not count, so such a user has a queue for each.
    #[test]
    fn a_user_whom_the_database_forgot_keeps_the_queue() {
        // A user who is not in the user database, but may cover `/etc/passwd` with another file for a while.
        let mut unshare = vec!["unshare", "--user", "--map-user=54321"];
        unshare.extend(["--map-group=54321", "--mount", "--keep-caps"]);
        let may =
            "! getent passwd 54321 && mount --bind /etc/passwd /etc/passwd && umount /etc/passwd";
        let mut c = Command::new(unshare[0]);
        c.args(&unshare[1..]).args(["sh", "-c", may]);
        if !c.output().is_ok_and(|o| o.status.success()) {
            eprintln!("not tested: this user may not make a user and a mount namespace");
            return;
        }
        let e = Env::new("forgot");
        // `$0` is qrun. Without `QRUN_HOME` the queue would be the real one for a user in the database.
        let script = r#"
            ! getent passwd 54321 >&2 || exit 9
            cd "$QRUN_HOME" && mkdir named other third || exit 9
            top=$PWD
            unset QRUN_HOME QRUN_CONFIG
            trap 'for lock in */.local/state/qrun/daemon.lock; do kill "$(cat "$lock")"; done' EXIT
            submit() {
                HOME="$top/$1" "$0" submit -- echo "$2"
            }
            submit other unknown && submit third unknown || exit 8
            {
                echo root:x:0:0::/root:/bin/sh
                echo "forgot:x:54321:54321::$top/named:/bin/sh"
            } >passwd
            mount --bind passwd /etc/passwd || exit 7
            submit other known || exit 6
            umount /etc/passwd && ! getent passwd 54321 >&2 || exit 5
            for home in other third none; do
                submit $home "$home" || exit 4
            done
            [ ! -e none ] || exit 3"#;
        let mut program = WITHOUT_MANAGER.to_vec();
        program.extend(unshare);
        program.extend(["sh", "-c", script]);
        let o = e.qrun_under(&program, &[]);
        assert_eq!(o.status.code(), Some(0), "{}", err(&o));
        // Two queues by `HOME`, then the one of the user.
        assert_eq!(out(&o), "0\n0\n0\n1\n2\n3\n", "{}", err(&o));
    }

    /// Where `/proc` is mounted with `hidepid`, `/proc/1/stat` is hidden from an ordinary user, and maybe not from each
    /// process of that user. Here it is covered instead, for the daemon, for the command, or for both.
    #[test]
    fn a_job_is_ended_as_a_whole_where_the_first_process_is_hidden() {
        let mut unshare = vec!["unshare", "--user", "--map-user=54321"];
        unshare.extend(["--map-group=54321", "--mount", "--keep-caps"]);
        let may = "mount --bind /dev/null /proc/1/stat && [ -z \"$(cat /proc/1/stat)\" ]";
        let mut c = Command::new(unshare[0]);
        c.args(&unshare[1..]).args(["sh", "-c", may]);
        if !c.output().is_ok_and(|o| o.status.success()) {
            eprintln!("not tested: this user may not make a user and a mount namespace");
            return;
        }
        let e = Env::new("hidden");
        // `$0` is qrun. `timeout` below a shell has a process group of its own, so only a job that is known is ended
        // as a whole.
        let script = r#"
            cd "$QRUN_HOME" || exit 9
            trap 'kill "$(cat daemon/daemon.lock)"' EXIT
            shown() { umount /proc/1/stat 2>/dev/null; [ -n "$(cat /proc/1/stat)" ]; }
            hidden() { shown && mount --bind /dev/null /proc/1/stat; }
            within_10s() {
                i=0
                until "$@"; do i=$((i + 1)); [ $i -lt 100 ] || return 1; sleep 0.1; done
            }
            lives() { grep -qv ') Z' "/proc/$(cat pid)/stat" 2>/dev/null; }
            submit() {
                rm -f pid
                "$qrun" submit -- sh -c 'timeout 60 sh -c "echo \$\$ >\"$QRUN_HOME/new\"; exec sleep 60"; true' &&
                    within_10s [ -s new ] && mv new pid && lives
            }
            qrun=$0
            for daemon in shown hidden; do
                for command in shown hidden; do
                    echo "daemon: $daemon, command: $command" >&2
                    $daemon && id=$(submit) || exit 8
                    $command || exit 7
                    "$qrun" cancel "$id" >&2 || exit 6
                    ! lives || exit 5
                    $daemon && submit >&2 || exit 8
                    $command || exit 7
                    kill -KILL "$(cat daemon/daemon.lock)"
                    "$qrun" run -- true >&2 || exit 4
                    ! lives || exit 3
                    old=$(cat daemon/daemon.lock)
                    kill "$old"
                    within_10s sh -c '! grep -qv ") Z" "/proc/$1/stat" 2>/dev/null' sh "$old" || exit 2
                done
            done"#;
        let mut program = vec!["env", "-u", "XDG_RUNTIME_DIR"];
        program.extend(["-u", "DBUS_SESSION_BUS_ADDRESS"]);
        program.extend(unshare);
        program.extend(["sh", "-c", script]);
        let o = e.qrun_under(&program, &[]);
        assert_eq!(o.status.code(), Some(0), "{}", err(&o));
    }

    /// `unshare --pid` without `--mount-proc`: `/proc` is the one from outside, and with `hidepid` it can show nothing of a job.
    #[test]
    fn a_command_in_a_pid_namespace_of_its_own_does_not_take_a_job_for_gone() {
        let mut unshare = vec!["unshare", "--user", "--map-user=54321"];
        unshare.extend(["--map-group=54321", "--mount", "--keep-caps"]);
        let may = "mount --bind /dev/null /proc/1/stat && unshare --pid --fork true";
        let mut c = Command::new(unshare[0]);
        c.args(&unshare[1..]).args(["sh", "-c", may]);
        if !c.output().is_ok_and(|o| o.status.success()) {
            eprintln!("not tested: this user may not make a user, a mount and a PID namespace");
            return;
        }
        let e = Env::new("inside");
        let script = r#"
            cd "$QRUN_HOME" || exit 99
            trap 'kill "$(cat daemon/daemon.lock)"' EXIT
            within_10s() {
                i=0
                until "$@"; do i=$((i + 1)); [ $i -lt 100 ] || return 1; sleep 0.1; done
            }
            lives() { grep -qv ') Z' "/proc/$(cat pid)/stat" 2>/dev/null; }
            gone() { ! lives; }
            crash() {
                rm -f pid
                "$qrun" submit -- sh -c 'echo $$ >"$QRUN_HOME/new"; mv "$QRUN_HOME/new" "$QRUN_HOME/pid"; exec sleep 60' >&2 &&
                    within_10s [ -s pid ] && lives && kill -KILL "$(cat daemon/daemon.lock)"
            }
            inside() { unshare --pid --fork "$qrun" status >&2; }
            qrun=$0
            crash || exit 98
            inside; [ $? = 125 ] || exit 97
            lives || exit 96
            "$qrun" status >&2 || exit 95
            gone || exit 94
            old=$(cat daemon/daemon.lock)
            kill "$old"
            within_10s sh -c '! grep -qv ") Z" "/proc/$1/stat" 2>/dev/null' sh "$old" || exit 93
            crash || exit 92
            kill -KILL "$(cat pid)"
            within_10s gone || exit 91
            # Nothing shows any more that the job has ended.
            mount --bind /dev/null /proc/1/stat || exit 90
            inside; [ $? = 125 ] || exit 89
            umount /proc/1/stat || exit 88
            inside || exit 87"#;
        let mut program = vec!["env", "-u", "XDG_RUNTIME_DIR"];
        program.extend(["-u", "DBUS_SESSION_BUS_ADDRESS"]);
        program.extend(unshare);
        program.extend(["sh", "-c", script]);
        let o = e.qrun_under(&program, &[]);
        assert_eq!(o.status.code(), Some(0), "{}", err(&o));
        let line = "run `qrun status` outside of this namespace";
        assert_eq!(err(&o).matches(line).count(), 2, "{}", err(&o));
    }

    /// Runs `script` as root of a user and a PID namespace of its own, which ends with it. In there, `on a COMMAND` and
    /// `on b COMMAND` run it like `docker exec` in two containers that share the queue, each with a folder of its own at
    /// `work`. False if this user may not make them.
    fn in_two_containers(e: &Env, script: &str) -> Option<Output> {
        let mut program = WITHOUT_MANAGER.to_vec();
        program.extend(["unshare", "--user", "--map-root-user", "--mount", "--pid"]);
        program.extend(["--fork", "--mount-proc", "--kill-child"]);
        let mut may = Command::new(program[0]);
        may.args(&program[1..]).args(["unshare", "--pid", "--fork"]);
        if !may.arg("true").output().is_ok_and(|o| o.status.success()) {
            eprintln!("not tested: this user may not make a user, a mount and a PID namespace");
            return None;
        }
        let start = r#"
            qrun=$0
            cd "$QRUN_HOME" && mkdir work shared a b && echo A >a/name && echo B >b/name || exit 99
            within_10s() {
                i=0
                until "$@"; do i=$((i + 1)); [ $i -lt 100 ] || return 1; sleep 0.1; done
            }
            # Start the container $1, with the folder $2 at `work`.
            up() {
                rm -f $1.up
                unshare --mount --pid --fork --mount-proc --kill-child sh -c '
                    mount --bind "$2" work && : >"$1.up" && exec sleep 100' sh $1 $2 &
                eval "$1=$!"
                within_10s [ -e $1.up ] || exit 98
            }
            first() { eval "cat /proc/\$$1/task/\$$1/children"; }
            # End it, and with it all that runs in it.
            down() { kill -KILL "$(first $1)" && { eval "wait \$$1"; true; }; }
            up a a
            up b b
            on() {
                target=$(first $1); shift
                nsenter -t $target -m -p -- sh -c 'cd "$1" && shift && exec "$@"' sh "$PWD/${at-work}" "$@"
            }
            # `timeout` gives the second `sleep` a process group of its own.
            job='timeout 60 sh -c "echo >\"\$QRUN_HOME/up\"; exec sleep 54321" & exec sleep 50'
            lives() { pgrep -fx 'sleep 54321' >&2; }
            gone() { ! lives; }
            submit() {
                rm -f up
                on a "$qrun" submit -- sh -c "$job" && within_10s [ -e up ] && lives
            }
            crash() { on a sh -c 'kill -KILL "$(cat "$QRUN_HOME/daemon/daemon.lock")"'; }
            "#;
        program.extend(["sh", "-c"]);
        let script = format!("{start}{script}");
        program.push(&script);
        Some(e.qrun_under(&program, &[]))
    }

    #[test]
    fn a_job_never_runs_with_the_files_of_another_container() {
        let e = Env::new("two-files");
        let script = r#"
            on a "$qrun" run -- cat name || exit 9
            on b "$qrun" run -- cat name; [ $? = 125 ] || exit 8
            # Nor is it attached to the same command there.
            on a "$qrun" submit -- sh -c 'sleep 1; cat name' || exit 7
            on b "$qrun" submit -- sh -c 'sleep 1; cat name'; [ $? = 125 ] || exit 6
            # What both have is no other folder, and what needs none works everywhere.
            at=shared on b "$qrun" run -- echo shared || exit 5
            on b "$qrun" wait 1 || exit 4
            # A folder that was mounted while the daemon runs is the same one in a sandbox that is made after that.
            on a mount --bind "$PWD/a" "$PWD/shared" || exit 3
            at=shared
            within_10s on a unshare --mount --pid --fork --mount-proc "$qrun" run -- grep -x A name || exit 2"#;
        let Some(o) = in_two_containers(&e, script) else {
            return;
        };
        assert_eq!(o.status.code(), Some(0), "{}", err(&o));
        assert!(!out(&o).lines().any(|l| l == "B"), "{}", out(&o));
        let lines = err(&o);
        let line = "qrun: not queued: the daemon runs outside of this container or sandbox, or in another one, where ";
        assert!(lines.matches(line).count() >= 2, "{lines}");
        // Not where the job runs in the right place.
        assert!(!lines.contains("the job sees this folder"), "{lines}");
    }

    #[test]
    fn a_queued_job_never_runs_with_the_files_of_another_container() {
        let e = Env::new("two-queued");
        let script = r#"
            echo S >shared/name
            queue() {
                on a "$qrun" submit -- sleep 54321 && on a "$qrun" submit -- cat name &&
                    at=shared on a "$qrun" submit -- cat name && within_10s lives
            }
            # The next daemon runs in the other container.
            queue && down a || exit 9
            on b "$qrun" status || exit 8
            up a a
            on a "$qrun" wait 1; [ $? = 125 ] || exit 7
            # Both have this one.
            on a "$qrun" wait 2 | grep -x S || exit 6
            down b || exit 5
            # The same container again.
            queue && down a || exit 4
            up a a
            on a "$qrun" wait 4 | grep -x A || exit 3
            on a "$qrun" wait 5 | grep -x S"#;
        let Some(o) = in_two_containers(&e, script) else {
            return;
        };
        assert_eq!(o.status.code(), Some(0), "{}{}", out(&o), err(&o));
        assert!(!out(&o).lines().any(|l| l == "B"), "{}", out(&o));
        let line = "work: the daemon that ran when this was queued has ended, and the one that runs now is in another";
        let both = format!("{}{}", out(&o), err(&o));
        assert_eq!(both.matches(line).count(), 1, "{both}");
    }

    /// The daemon still has the old folder at `work`, whatever that is called now.
    #[test]
    fn a_folder_that_was_replaced_is_not_that_of_the_daemon() {
        let e = Env::new("two-replaced");
        let script = r#"
            on a "$qrun" run -- cat name || exit 9
            mv a old && mkdir a && echo NEW >a/name || exit 8
            up c a
            on c "$qrun" run -- cat name; [ $? = 125 ] || exit 7
            on a "$qrun" run -- grep A name || exit 6
            up d old
            on d "$qrun" run -- grep -x A name"#;
        if let Some(o) = in_two_containers(&e, script) {
            assert_eq!(o.status.code(), Some(0), "{}{}", out(&o), err(&o));
        }
    }

    #[test]
    fn a_job_is_cancelled_as_a_whole_from_another_pid_namespace() {
        let e = Env::new("two-cancel");
        let script = r#"
            submit || exit 9
            on b "$qrun" cancel 0 || exit 8
            gone || exit 7
            submit || exit 6
            # From outside, and with a `/proc` in which the command itself has another number.
            "$qrun" cancel 1 || exit 5
            gone || exit 4
            submit || exit 3
            unshare --pid --fork "$qrun" cancel 2 || exit 2
            gone"#;
        if let Some(o) = in_two_containers(&e, script) {
            assert_eq!(o.status.code(), Some(0), "{}", err(&o));
        }
    }

    #[test]
    fn no_job_starts_beside_that_of_a_dead_daemon_in_another_container() {
        let e = Env::new("two-crash");
        let script = r#"
            submit && crash || exit 9
            for try in 1 2; do
                on b "$qrun" run -- true; [ $? = 125 ] && lives || exit 8
            done
            "$qrun" status; [ $? = 125 ] && lives || exit 7
            on a "$qrun" status || exit 6
            gone || exit 5
            # The container ends, and its jobs with it.
            submit && crash && down a || exit 4
            on b "$qrun" run -- echo next || exit 3
            gone"#;
        let Some(o) = in_two_containers(&e, script) else {
            return;
        };
        let lines = err(&o);
        assert_eq!(o.status.code(), Some(0), "{lines}");
        let line = "run `qrun status` where that daemon ran";
        assert_eq!(lines.matches(line).count(), 3, "{lines}");
        assert!(!lines.contains("kill"), "{lines}");
        assert!(out(&o).contains("\nnext\n"), "{}", out(&o));
    }

    /// Daemon, job and command under one `unshare --pid --fork`: no number in this `/proc` is one of theirs.
    #[test]
    fn a_job_that_nobody_can_find_in_proc_holds_the_queue() {
        let e = Env::new("two-unseen");
        let script = r#"
            unshare --pid --fork --kill-child sh -c '
                "$0" submit -- sh -c "$1" || exit 9
                i=0
                until [ -e up ]; do i=$((i + 1)); [ $i -lt 100 ] || exit 8; sleep 0.1; done
                kill -KILL "$(cat daemon/daemon.lock)"
                "$0" status; [ $? = 125 ]' "$qrun" "$job" || exit 7
            within_10s gone || exit 6
            "$qrun" status"#;
        let Some(o) = in_two_containers(&e, script) else {
            return;
        };
        let lines = err(&o);
        assert_eq!(o.status.code(), Some(0), "{lines}");
        assert!(
            lines.contains("cannot be found, because /proc is"),
            "{lines}"
        );
        assert!(!lines.contains("kill"), "{lines}");
    }

    /// The daemon has the number 1 in there. Here that is another process, and nobody must be told to end it.
    #[test]
    fn a_number_from_another_container_is_not_named() {
        let mut unshare = vec!["unshare", "--user", "--map-root-user", "--pid", "--fork"];
        unshare.push("--kill-child");
        let mut c = Command::new(unshare[0]);
        c.args(&unshare[1..]).arg("true");
        if !c.output().is_ok_and(|o| o.status.success()) {
            eprintln!("not tested: this user may not make a PID namespace");
            return;
        }
        let e = Env::new("number");
        let mut c = Command::new(unshare[0]);
        c.args(&unshare[1..]).arg(e.command().get_program());
        for (key, value) in e.command().get_envs() {
            c.env(key, value.unwrap());
        }
        c.arg("daemon");
        let mut daemon = Background::start(c);
        assert!(within_10s(|| e.daemon_file("socket").exists()));
        let number = std::fs::read_to_string(e.daemon_file("daemon.lock"));
        assert_eq!(number.unwrap(), "1");
        // It is in nobody's way as long as it answers.
        assert_eq!(e.qrun(&["status"]).status.code(), Some(0));

        let second = e.qrun(&["daemon"]);
        std::fs::remove_dir_all(e.daemon_file("jobs")).unwrap();
        let id = e.submit("test", "echo it ran");
        e.wait_for_state(&id, "Done");
        // What the job's shell wrote, which a command can show too.
        let mut logs = std::fs::read_dir(e.daemon_file("task_logs")).unwrap();
        let printed = std::fs::read_to_string(logs.next().unwrap().unwrap().path()).unwrap();
        let waited = e.qrun(&["wait", &id]);
        std::fs::remove_file(e.daemon_file("socket")).unwrap();

        let o = e.qrun(&["status"]);
        let unshare = daemon.0.as_mut().unwrap();
        assert!(matches!(unshare.try_wait(), Ok(None)), "the daemon ended");
        unshare.kill().unwrap();
        daemon.output();
        assert_one_error_line(&o, 125);
        let said = ": a daemon still runs, but cannot be reached: its files may be gone, or it is slow to start (try again; \
                    if that does not help, it has to be ended where it was started, ";
        assert!(err(&o).contains(said), "{}", err(&o));
        assert!(!err(&o).contains("kill"), "{}", err(&o));

        assert_eq!(second.status.code(), Some(125));
        assert_eq!(err(&second), another_daemon(&e));
        assert_eq!(waited.status.code(), Some(125), "{}", err(&waited));
        let advice = format!(
            "stop the daemon with kill (its process id is in {}; if it was started in another container, the number \
             counts only there); ",
            e.daemon_file("pueue.pid").display()
        );
        for text in [&printed, &out(&waited)] {
            assert!(text.contains(&advice), "{text}");
        }
    }

    /// The daemon's directory was deleted or moved, or only the files in it are gone, so nobody can reach it. No
    /// second one is started beside it before it has ended, and it is left alone.
    #[test]
    fn a_daemon_whose_directory_is_gone_gets_no_second_one() {
        std::thread::scope(|s| {
            let ways = ["deleted", "moved", "emptied"];
            for (with_manager, way) in ways.iter().flat_map(|w| [(true, *w), (false, *w)]) {
                s.spawn(move || {
                    let (e, other) = (Env::new("gone"), Env::new("gone-not"));
                    assert_eq!(
                        status(&e, with_manager).output().unwrap().status.code(),
                        Some(0)
                    );
                    let lost = Lost(e.daemon_pid().expect("a running daemon"));
                    let began = e.home.join("began");
                    let id = e.submit("test", &format!("echo >'{}'; sleep 60", began.display()));
                    assert!(within_10s(|| began.exists()), "the job does not run");
                    // The daemon saves the queue after the start of the job.
                    e.wait_for_state(&id, "Running");
                    let dir = e.home.join("daemon");
                    match way {
                        "moved" => std::fs::rename(&dir, e.home.join("away")).unwrap(),
                        "deleted" => std::fs::remove_dir_all(&dir).unwrap(),
                        _ => {
                            let mut rm = Command::new("sh");
                            rm.args(["-c", r#"rm -rf "${0:?}"/*"#]).arg(&dir);
                            assert!(rm.status().unwrap().success());
                        }
                    }
                    let o = status(&e, with_manager).output().unwrap();
                    match way {
                        "moved" => {
                            assert_one_error_line(&o, 125);
                            let away = e.home.canonicalize().unwrap().join("away");
                            let said = format!(
                                "moved to {}: move it back; kill {} ends it",
                                away.display(),
                                lost.0
                            );
                            assert!(err(&o).contains(&said), "{}", err(&o));
                        }
                        _ => assert_names_the_lost_daemon(&o, &lost.0),
                    }
                    assert!(lost.lives(), "it was stopped");
                    assert_eq!(e.daemon_pid(), None);

                    // It is in the way of no other queue.
                    let o = status(&other, with_manager).output().unwrap();
                    assert_eq!(o.status.code(), Some(0), "{}", err(&o));

                    // A daemon that is just ending is waited for.
                    let waits = Background::start(status(&e, with_manager));
                    std::thread::sleep(Duration::from_millis(500));
                    assert_eq!(e.daemon_pid(), None);
                    signal(&lost.0, "-TERM");
                    let o = waits.output_within_10s();
                    assert_eq!(o.status.code(), Some(0), "{}", err(&o));
                    assert!(!lost.lives());
                    assert!(e.daemon_pid().is_some());
                });
            }
        });
    }

    /// As when the processes of a container are to be seen on its host: the daemon in there has the same path,
    /// but another folder.
    #[test]
    fn a_lost_daemon_of_another_container_is_in_nobodys_way() {
        let unshare = ["unshare", "--user", "--map-root-user", "--mount"];
        let mut c = Command::new(unshare[0]);
        c.args(&unshare[1..])
            .args(["mount", "-t", "tmpfs", "tmpfs", "/mnt"]);
        if !c.output().is_ok_and(|o| o.status.success()) {
            eprintln!("not tested: this user may not make a mount namespace");
            return;
        }
        let e = Env::new("mount");
        // `$0` is qrun.
        let script = r#"
            mount -t tmpfs tmpfs "$QRUN_HOME" && "$0" status >&2 && cat "$QRUN_HOME/daemon/daemon.lock" &&
            rm -r "$QRUN_HOME/daemon" && mkdir "$QRUN_HOME/daemon""#;
        let mut program = WITHOUT_MANAGER.to_vec();
        program.extend(unshare);
        program.extend(["sh", "-c", script]);
        let o = e.qrun_under(&program, &[]);
        assert_eq!(o.status.code(), Some(0), "{}", err(&o));
        let lost = Lost(out(&o));
        assert!(lost.lives(), "{}", lost.0);
        let o = e.qrun(&["status"]);
        assert_eq!(o.status.code(), Some(0), "{}", err(&o));
        assert!(lost.lives() && e.daemon_pid().is_some());
    }
}

#[test]
fn a_cancelled_queued_task_is_reported_as_cancelled() {
    let e = Env::new("cancel");
    e.submit("test", "sleep 60");
    let (run, id) = e.run_beside("echo hi");
    let wait = e.wait_beside(&id);
    // Leaves an empty log, which must not survive the cancel.
    assert_eq!(e.qrun(&["log", &id]).status.code(), Some(0));
    std::thread::sleep(Duration::from_millis(1100));

    let o = e.qrun(&["cancel", &id]);
    assert_eq!(o.status.code(), Some(0), "{}", err(&o));
    assert_eq!(out(&o), format!("qrun: cancelled task {id}\n"));
    assert_eq!(e.task_state(&id), None);

    let run = run.output();
    assert_eq!(run.status.code(), Some(130), "{}{}", out(&run), err(&run));
    let s = out(&run);
    let start = format!("qrun: no output\nqrun: task {id} cancelled (exit 130), waited ");
    let waited = s.strip_prefix(&start).expect(&s);
    let waited = waited.strip_suffix("s, ran 0s, no log\n").expect(&s);
    assert!(waited.parse::<f64>().unwrap() >= 1.0, "{s}");
    // The one that was blocked and one that comes later.
    let result = &e.results(&id)[0];
    let later = saved_line(result, "UTC", "sh -c 'echo hi'") + &s;
    let mut c = e.command();
    c.env("TZ", "UTC").args(["wait", &id]);
    for (o, s) in [(wait.output(), s), (c.output_in_time(), later)] {
        assert_eq!(o.status.code(), Some(130), "{}", err(&o));
        assert_eq!(out(&o), s);
    }

    assert_eq!(result["result"], "cancelled");
    assert_eq!(result["exit"], 130);
    assert_eq!(result["ran_s"], 0.0);
    assert_eq!(result["log"], Value::Null);
    assert_eq!(result["group"], "test");
    let o = e.qrun(&["log", &id]);
    assert_one_error_line(&o, 125);
    assert_eq!(err(&o), format!("qrun: no log for task {id}\n"));
}

/// Stashed by somebody else's pueue: it has no queue time.
#[test]
fn a_stashed_task_can_be_cancelled() {
    let e = Env::new("stash");
    let id = "1000000000";
    assert_eq!(e.qrun(&["status"]).status.code(), Some(0));
    e.ask_daemon(Request::Add(AddRequest {
        command: "true".into(),
        path: e.home.clone(),
        group: "default".into(),
        stashed: true,
        ..AddRequest::default()
    }));
    std::thread::sleep(Duration::from_millis(1100));
    let o = e.qrun(&["cancel", id]);
    assert_eq!(o.status.code(), Some(0), "{}", err(&o));
    assert_eq!(e.qrun(&["wait", id]).status.code(), Some(130));
    let result = &e.results(id)[0];
    assert!(result["waited_s"].as_f64().unwrap() >= 1.0, "{result}");
}

/// Removed by somebody else's pueue. pueue gives it the id that a cancelled task had.
#[test]
fn a_task_that_disappears_is_not_reported_as_cancelled() {
    let e = Env::new("vanish");
    e.submit("test", "sleep 60");
    let cancelled = e.submit("test", "echo cancelled");
    assert_eq!(e.qrun(&["cancel", &cancelled]).status.code(), Some(0));

    let (run, id) = e.run_beside("echo hi");
    std::thread::sleep(Duration::from_millis(500));
    e.ask_daemon(Request::Remove(vec![1]));
    let o = run.output();
    assert_eq!(o.status.code(), Some(125), "{}", out(&o));
    assert_eq!(out(&o), "");
    let gone = format!("qrun: task {id} is gone (cancelled or already removed?)\n");
    assert!(err(&o).ends_with(&gone), "{}", err(&o));
}

#[test]
fn a_cancel_that_cannot_be_saved_leaves_the_task_queued() {
    let e = Env::new("nosave");
    e.submit("test", "sleep 60");
    let id = e.submit("test", "echo hi");
    std::fs::write(e.home.join("logs"), "not a directory").unwrap();
    let o = e.qrun(&["cancel", &id]);
    assert_one_error_line(&o, 125);
    assert_eq!(e.task_state(&id).as_deref(), Some("Queued"));
}

/// pueue does not remove a task that another one depends on.
#[test]
fn a_cancel_that_the_daemon_refuses_leaves_no_result() {
    let e = Env::new("refuse");
    // From here on, qrun's numbers are not those of pueue.
    assert_eq!(e.run(&[], &["true"]).status.code(), Some(0));
    e.submit("test", "sleep 60");
    let id = e.submit("test", "echo hi");
    e.ask_daemon(Request::Add(AddRequest {
        command: "true".into(),
        path: e.home.clone(),
        group: "test".into(),
        dependencies: vec![1],
        ..AddRequest::default()
    }));
    let o = e.qrun(&["cancel", &id]);
    assert_eq!(id, "2");
    assert_eq!(o.status.code(), Some(125));
    assert_eq!(err(&o), "qrun: the daemon refused to remove task 2\n");
    // It is not held any longer either.
    assert_eq!(e.told_state(&id).as_deref(), Some("queued"));
    assert_eq!(e.task_state(&id).as_deref(), Some("Queued"));
    assert!(e.results(&id).is_empty());

    for id in ["1000000002", &id] {
        let o = e.qrun(&["cancel", id]);
        assert_eq!(o.status.code(), Some(0), "{}", err(&o));
        assert_eq!(e.qrun(&["wait", id]).status.code(), Some(130));
    }
}

#[test]
fn a_task_that_starts_while_it_is_cancelled_is_killed() {
    let e = Env::new("starts");
    e.submit(
        "test",
        &format!(
            "until [ -e '{}/go' ]; do sleep 0.05; done",
            e.home.display()
        ),
    );
    let started = e.home.join("started");
    let (run, id) = e.run_beside(&format!("echo $$ > {}; exec sleep 60", started.display()));
    let (go, up) = (e.home.join("go"), started.clone());
    let called = e.before_request("Stash", move || {
        std::fs::write(go, "").unwrap();
        within_10s(|| std::fs::read_to_string(&up).is_ok_and(|s| s.ends_with('\n')));
    });

    let o = e.qrun(&["cancel", &id]);
    assert!(*called.lock().unwrap());
    assert_eq!(o.status.code(), Some(0), "{}", err(&o));
    assert_eq!(out(&o), format!("qrun: cancelled task {id}\n"));
    let pid = std::fs::read_to_string(&started).unwrap();
    assert_eq!(process(pid.trim()), None, "still running");
    let run = run.output();
    assert_eq!(run.status.code(), Some(137), "{}{}", out(&run), err(&run));
    assert!(out(&run).contains(" killed (exit 137), "), "{}", out(&run));
    let results = e.results(&id);
    assert_eq!(results.len(), 1);
    assert_eq!(results[0]["result"], "killed");
}

/// Once a child of the job ignores it, and once the job's first process and all that it starts.
#[test]
fn a_job_that_ignores_sigterm_is_ended_before_the_next_one_starts() {
    for child in [true, false] {
        let e = Env::new(if child { "deaf1" } else { "deaf2" });
        let ready = e.home.join("ready");
        let deaf = format!("trap '' TERM; touch {}; sleep 60; true", ready.display());
        let deaf = if child {
            format!("({deaf}); true")
        } else {
            deaf
        };
        let id = e.submit("test", &format!("{}; {deaf}", e.note_group("a")));
        let group = e.job_group("a");
        assert!(within_10s(|| ready.exists()), "it has not started");
        let next = e.submit("test", &e.check_alone("a"));

        let mut c = e.command();
        c.args(["cancel", &id]);
        let o = Background::start(c).output_within_10s();
        let line = format!("qrun: cancelled task {id}\n");
        assert_eq!(out(&o), line, "{}", err(&o));
        e.assert_wait(&next, 0, "\nalone\n");
        assert_eq!(group.processes(), [""; 0]);
        e.assert_wait(&id, 137, KILLED);
    }
}

/// Paused by somebody else's pueue.
#[test]
fn a_paused_task_can_be_cancelled() {
    let e = Env::new("paused");
    let id = e.submit("test", "echo hi; sleep 60");
    let so_far = || out(&e.qrun(&["log", "--print", &id]));
    assert!(within_10s(|| so_far() == "hi\n"), "{}", so_far());
    let tasks = TaskSelection::TaskIds(vec![0]);
    e.ask_daemon(PauseRequest { tasks, wait: false }.into());
    e.wait_for_state(&id, "Paused");
    let o = e.qrun(&["cancel", &id]);
    assert_eq!(
        out(&o),
        format!("qrun: cancelled task {id}\n"),
        "{}",
        err(&o)
    );
    let o = e.qrun(&["wait", &id]);
    assert_eq!(o.status.code(), Some(137), "{}", err(&o));
    assert!(
        out(&o).contains("\nhi\nqrun: task 0 killed "),
        "{}",
        out(&o)
    );
}

impl Env {
    /// Cancel a job that gets a SIGHUP while it is stopped, and that the daemon sees ended before it is asked for the
    /// kill.
    fn cancel_with_hangup(&self, script: &str) -> (String, Output) {
        let id = self.submit("test", &format!("{}; {script}", self.note_group("a")));
        let group = self.job_group("a");
        assert!(within_10s(|| group.sleeps() == 1), "it does not run");
        let state = self.daemon_file("state.json");
        let ended = Arc::new(Mutex::new(false));
        let seen = ended.clone();
        self.before_request("Kill", move || {
            signal(&group.0, "-HUP");
            // macOS can end it without this, and then it is gone. Whether it has ended is seen below.
            let _ = Command::new("kill").args(["-CONT", &group.0]).output();
            let done = || std::fs::read_to_string(&state).is_ok_and(|s| s.contains("\"Done\""));
            *seen.lock().unwrap() = within_10s(done);
        });
        let o = self.qrun(&["cancel", &id]);
        assert!(*ended.lock().unwrap(), "{}{}", out(&o), err(&o));
        (id, o)
    }
}

#[test]
fn a_job_that_the_system_ends_while_it_is_cancelled_is_cancelled() {
    let e = Env::new("hangup");
    let (id, o) = e.cancel_with_hangup("sleep 60; true");
    assert_eq!(
        out(&o),
        format!("qrun: cancelled task {id}\n"),
        "{}",
        err(&o)
    );
    e.assert_wait(&id, 137, KILLED);
}

/// On Linux the first process can be one more shell, which has no trap.
#[cfg(target_os = "macos")]
#[test]
fn a_job_that_ends_with_its_own_code_while_it_is_cancelled_keeps_it() {
    let e = Env::new("caught");
    let (id, o) = e.cancel_with_hangup("trap 'exit 3' HUP; sleep 60; true");
    let line = format!("qrun: task {id} had already ended, failed (exit 3)\n");
    assert_eq!(out(&o), line, "{}", err(&o));
    e.assert_wait(&id, 3, " failed (exit 3), ");
}

#[test]
fn cancel_says_that_a_job_had_already_ended() {
    let e = Env::new("ended");
    for (script, result) in [
        ("true", "ok (exit 0)"),
        ("exit 3", "failed (exit 3)"),
        // The whole job: with some shells as /bin/sh one of them waits for this one.
        ("kill -KILL 0", "killed (exit 137)"),
    ] {
        let id = e.submit("test", script);
        let ended = within_10s(|| e.task_state(&id).as_deref() == Some("Done"));
        assert!(ended, "{script}");
        let o = e.qrun(&["cancel", &id]);
        assert_eq!(o.status.code(), Some(0), "{}", err(&o));
        let line = format!("qrun: task {id} had already ended, {result}\n");
        assert_eq!(out(&o), line);
        assert!(out(&e.qrun(&["wait", &id])).contains(result));
        // It was collected.
        let o = e.qrun(&["cancel", &id]);
        assert_one_error_line(&o, 125);
        assert_eq!(err(&o), format!("qrun: no task {id}\n"));
    }
}

#[test]
fn cancel_and_waiters_may_collect_a_running_task_together() {
    let e = Env::new("both");
    assert_eq!(e.qrun(&["status"]).status.code(), Some(0));
    let (run, id) = e.run_beside("sleep 60");
    assert!(within_10s(
        || e.task_state(&id).as_deref() == Some("Running")
    ));
    let waits: Vec<_> = (0..3).map(|_| e.wait_beside(&id)).collect();
    std::thread::sleep(Duration::from_millis(500));
    let o = e.qrun(&["cancel", &id]);
    assert_eq!(o.status.code(), Some(0), "{}", err(&o));
    for w in waits.into_iter().chain([run]) {
        let o = w.output();
        assert_eq!(o.status.code(), Some(137), "{}{}", out(&o), err(&o));
    }

    // The task ends by itself after `cancel` has seen it run, and before it is stopped. Nobody else asks for
    // the status meanwhile. The first request is whether the daemon answers, the second is that look.
    let go = e.home.join("go");
    let script = format!("until [ -e {} ]; do sleep 0.05; done; exit 3", go.display());
    let id = e.submit("test", &script);
    assert!(within_10s(
        || e.task_state(&id).as_deref() == Some("Running")
    ));
    let state = e.daemon_file("state.json");
    let called = e.before_last_request(&["Status", "Status", "Status"], move || {
        std::fs::write(go, "").unwrap();
        within_10s(|| std::fs::read_to_string(&state).is_ok_and(|s| !s.contains("\"Running\":{")));
    });
    let o = e.qrun(&["cancel", &id]);
    assert!(*called.lock().unwrap());
    assert_eq!(o.status.code(), Some(0), "{}", err(&o));
    let line = format!("qrun: task {id} had already ended, failed (exit 3)\n");
    assert_eq!(out(&o), line);
    e.assert_wait(&id, 3, " failed (exit 3), ");
}

const QRUN: &str = env!("CARGO_BIN_EXE_qrun");

/// What only the tests of qrun inside a job need.
impl Env {
    /// What a job has printed, once it has ended. One that waits for itself is cancelled, or it would
    /// outlive the test.
    fn printed(&self, id: &str) -> String {
        if !within_10s(|| self.task_state(id).is_none_or(|s| s == "Done")) {
            let table = out(&self.qrun(&["status", "--json"]));
            self.qrun(&["cancel", id]);
            panic!("task {id} does not end: {table}");
        }
        let o = self.qrun(&["wait", id]);
        assert_eq!(o.status.code(), Some(0), "{}{}", out(&o), err(&o));
        std::fs::read_to_string(log_path(&o)).unwrap()
    }

    fn last_id(&self) -> String {
        std::fs::read_to_string(self.daemon_file("last-id")).unwrap()
    }
}

const OWN: &str = "the job this command runs in";
const OUTER: &str = "which the job of this command was queued from";
const ALONE: &str = "run this command without qrun";

/// `whose` job it is, and what the command can do `instead`.
fn refusal(id: &str, whose: &str, group: &str, instead: &str) -> String {
    format!("qrun: task {id}, {whose}, already holds a place in group {group}; {instead}\n")
}

fn later(id: &str, state: &str) -> String {
    format!("still {state}: once this job has ended, qrun wait {id} prints its result")
}

#[test]
fn a_run_in_the_group_of_its_own_job_is_refused() {
    let e = Env::new("own");
    let script = format!("{QRUN} run -g test -- echo inner; echo \"exit $?\"");
    let outer = e.submit("test", &script);
    let next = e.submit("test", "echo next");
    let refused = refusal(&outer, OWN, "test", ALONE) + "exit 125\n";
    assert_eq!(e.printed(&outer), refused);
    assert_eq!(e.printed(&next), "next\n");
    assert_eq!(e.last_id(), next, "the inner run queued something");
}

#[test]
fn a_run_in_the_group_of_an_outer_job_is_refused() {
    let e = Env::new("outer");
    let inner = format!("{QRUN} run -g test -- echo inner; echo \"exit $?\"");
    let outer = e.submit("test", &format!("{QRUN} run -g gpu -- sh -c '{inner}'"));
    let printed = e.printed(&outer);
    let refused = circle(&outer, "1", ALONE);
    assert!(printed.contains(&refused), "{printed}");
    assert_eq!(e.last_id(), "1", "the inner run queued something");
}

/// The outer job waits for nobody, so it ends, and nobody waits for himself.
#[test]
fn a_run_in_the_group_of_an_outer_job_that_waits_for_nobody_is_told_to_submit() {
    let e = Env::new("outer2");
    let (tried, run) = (e.home.join("tried"), format!("{QRUN} run -g test --"));
    let inner = format!(
        "{run} echo inner; echo \"exit $?\"; {QRUN} submit -g test -- echo later 2>/dev/null; touch {}",
        tried.display()
    );
    let outer = format!("{QRUN} submit -g gpu -- sh -c '{inner}'; {}", until(&tried));
    let outer = e.submit("test", &outer);
    let instead = "queue this command with qrun submit, which does not wait";
    let refused = refusal(&outer, OUTER, "test", instead) + "exit 125\n2\n";
    e.printed(&outer);
    assert_eq!(e.printed("1"), refused);
    assert_eq!(e.printed("2"), "later\n");
}

/// Whoever ran the command without qrun would run it twice.
#[test]
fn a_refused_run_of_a_command_that_is_already_queued_names_its_task() {
    let e = Env::new("twice");
    let script = format!(
        "{QRUN} submit -g test -- echo later 2>/dev/null; {QRUN} run -g test -- echo later; echo \"exit $?\""
    );
    let outer = e.submit("test", &script);
    let instead = format!(
        "the same command is already task 1, {}",
        later("1", "queued")
    );
    let refused = refusal(&outer, OWN, "test", &instead);
    assert_eq!(e.printed(&outer), format!("1\n{refused}exit 125\n"));
    assert_eq!(e.printed("1"), "later\n");
    assert_eq!(e.last_id(), "1");
}

#[test]
fn a_wait_that_would_never_end_is_refused() {
    let e = Env::new("wait");
    // The first job, so its id is 0. It waits for one that is queued behind it, for itself, and from a
    // job in another group for itself again.
    let script = format!(
        "id=$({QRUN} submit -g test -- echo later 2>/dev/null)
        {QRUN} wait $id; echo \"exit $?\"
        {QRUN} wait 0; echo \"exit $?\"
        {QRUN} run -g gpu -- sh -c '{QRUN} wait 0; echo \"exit $?\"'"
    );
    let outer = e.submit("test", &script);
    assert_eq!(outer, "0");
    let printed = e.printed(&outer);
    let refused = |id, state| {
        let instead = format!("task {id} is {}", later(id, state));
        refusal("0", OWN, "test", &instead) + "exit 125\n"
    };
    let own = refused("1", "queued") + &refused("0", "running");
    let rest = printed.strip_prefix(&own).expect(&printed);
    let instead = format!("task 0 is {}", later("0", "running"));
    assert!(rest.contains(&circle("0", "2", &instead)), "{rest}");
    assert_eq!(e.printed("1"), "later\n");
}

#[test]
fn a_job_that_has_ended_holds_nothing() {
    let e = Env::new("ended");
    let file = |name: &str| e.home.join(name).to_str().unwrap().to_string();
    let (tried, ended) = (file("tried"), file("ended"));
    let until = |path: &str| format!("while [ ! -e {path} ]; do sleep 0.1; done");
    let run = format!("{QRUN} run -g test --");
    // Left running by the first job, and one that is still queued when that has ended.
    let running = format!(
        "{run} true; echo \"exit $?\"; touch {tried}; {}; {run} printenv QRUN_HOLDERS",
        until(&ended)
    );
    let queued = format!("{run} echo inner");
    let submit = format!("{QRUN} submit -g gpu -- sh -c");
    let first = e.submit(
        "test",
        &format!(
            "{submit} '{running}'; {submit} '{queued}'; {}",
            until(&tried)
        ),
    );
    e.printed(&first);
    std::fs::write(&ended, "").unwrap();

    let printed = e.printed("1");
    let instead = "queue this command with qrun submit, which does not wait";
    let refused = refusal(&first, OUTER, "test", instead) + "exit 125\n";
    let rest = printed.strip_prefix(&refused).expect(&printed);
    assert!(rest.contains("ok (exit 0)"), "{rest}");
    // The job that queued it and itself. The first one has ended, and the list must not grow for ever.
    // It also names the job that these tests run in, if there is one, but that is of another daemon.
    let own = format!("{}/daemon", e.home.file_name().unwrap().to_str().unwrap());
    assert_eq!(rest.matches(&own).count(), 2, "{rest}");
    let printed = e.printed("2");
    assert!(printed.contains("\ninner\n"), "{printed}");
}

#[test]
fn inside_a_job_only_a_wait_for_itself_is_refused() {
    let (e, other) = (Env::new("in"), Env::new("in2"));
    let run = format!("{QRUN} run -g test --");
    let [here, there] = [&e, &other].map(|e| format!("QRUN_HOME={}", e.home.display()));
    let back = format!("{here} {run} echo back; echo \"back $?\"");
    let script = format!(
        "{run} true 2>/dev/null; echo \"held $?\"
        {QRUN} run -g gpu -- true >/dev/null 2>&1; echo \"group $?\"
        {there} {run} true >/dev/null 2>&1; echo \"home $?\"
        {there} {run} sh -c '{back}' 2>/dev/null | grep back
        {QRUN} status | grep -c running
        {QRUN} log 0 2>/dev/null | grep -c -- -0.log
        {QRUN} submit -g test -- echo later 2>/dev/null
        QRUN_HOLDERS=x {QRUN} run -g gpu -- echo odd >/dev/null 2>&1; echo \"odd $?\""
    );
    let id = e.submit("test", &script);
    assert_eq!(id, "0");
    let expected = "held 125\ngroup 0\nhome 0\nback 125\n1\n1\n2\nodd 0\n";
    assert_eq!(e.printed(&id), expected);
    assert_eq!(e.printed("2"), "later\n");
}

/// It is not known then what holds the group, so the inner `run` waits like any other.
#[test]
fn a_job_that_clears_its_environment_is_not_refused() {
    let e = Env::new("cleared");
    let script = format!("env -u QRUN_HOLDERS {QRUN} run -g test -- echo inner");
    let outer = e.submit("test", &script);
    e.wait_for_state("1", "Queued");
    assert_eq!(e.qrun(&["cancel", &outer]).status.code(), Some(0));
    e.assert_wait("1", 0, "\ninner\n");
}

/// A shell line that waits for a file.
fn until(path: &Path) -> String {
    format!("until [ -e {} ]; do sleep 0.05; done", path.display())
}

fn circle(blocker: &str, job: &str, instead: &str) -> String {
    format!(
        "qrun: task {blocker} waits for task {job}, the job this command runs in, and they could wait for \
         each other for ever; {instead}\nexit 125\n"
    )
}

/// What only the tests of jobs that wait for each other need.
impl Env {
    /// Like `printed`, but if the first job does not end, all of them are cancelled.
    fn all_printed(&self, ids: &[&str]) -> Vec<String> {
        if !within_10s(|| self.task_state(ids[0]).is_none_or(|s| s == "Done")) {
            let table = out(&self.qrun(&["status", "--json"]));
            for id in ids {
                self.qrun(&["cancel", id]);
            }
            panic!("task {} does not end: {table}", ids[0]);
        }
        ids.iter().map(|id| self.printed(id)).collect()
    }
}

#[test]
fn of_two_jobs_that_wait_for_each_others_group_the_second_is_refused() {
    let e = Env::new("circle");
    let [both, waits] = ["both", "waits"].map(|n| e.home.join(n));
    let run = format!("{QRUN} run -g");
    let first = format!("{}; {run} gpu -- echo inner", until(&both));
    let first = e.submit("test", &first);
    let second = format!("{}; {run} test -- echo b; echo \"exit $?\"", until(&waits));
    let second = e.submit("gpu", &second);
    e.wait_for_state(&first, "Running");
    e.wait_for_state(&second, "Running");
    std::fs::write(both, "").unwrap();
    e.wait_for_state("2", "Queued");
    std::fs::write(waits, "").unwrap();

    let printed = e.all_printed(&[&second, &first]);
    assert_eq!(printed[0], circle(&first, &second, ALONE));
    assert!(printed[1].contains("\ninner\n"), "{}", printed[1]);
    assert_eq!(e.last_id(), "2", "the refused run queued something");
}

/// Job 0 is queued in `gpu` from outside and calls `run` in `test`; job 1 in `test` attaches to it.
#[test]
fn a_job_and_the_task_it_attached_to_do_not_wait_for_each_other() {
    for attached_first in [true, false] {
        let e = Env::new(if attached_first { "att1" } else { "att2" });
        let [go, note, calls] = ["go", "note", "calls"].map(|n| e.home.join(n));
        let run = format!("{QRUN} run -g");
        let task = format!("{}; {run} test -- echo inner; echo \"exit $?\"", until(&go));
        let file = e.home.join("task.sh");
        std::fs::write(&file, task).unwrap();
        let command = format!("sh {}", file.display());
        let gpu = ["submit", "-g", "gpu", "--", "sh", file.to_str().unwrap()];
        assert_eq!(out(&e.qrun(&gpu)), "0\n");
        let attach = format!(
            "{}; {run} gpu -- {command} 2>{}; echo \"exit $?\"; cat {1}; {QRUN} wait 0; echo \"exit $?\"",
            until(&calls),
            note.display()
        );
        assert_eq!(e.submit("test", &attach), "1");
        e.wait_for_state("0", "Running");
        e.wait_for_state("1", "Running");

        if attached_first {
            std::fs::write(calls, "").unwrap();
            let attached = || std::fs::read_to_string(&note).is_ok_and(|s| s.contains("attached"));
            assert!(within_10s(attached));
            std::fs::write(go, "").unwrap();
            let printed = e.all_printed(&["1"]);
            // Its first call prints what the refused task printed.
            assert!(
                printed[0].contains(&circle("1", "0", ALONE)),
                "{}",
                printed[0]
            );
        } else {
            std::fs::write(go, "").unwrap();
            e.wait_for_state("2", "Queued");
            std::fs::write(calls, "").unwrap();
            let printed = e.all_printed(&["1", "0"]);
            // The `run` would attach to task 0, and running it without qrun would be a second one.
            let state = later("0", "running");
            let run = circle(
                "0",
                "1",
                &format!("the same command is already task 0, {state}"),
            );
            let (line, exit) = run.split_at(run.find("exit 125").unwrap());
            let wait = circle("0", "1", &format!("task 0 is {state}"));
            assert_eq!(printed[0], format!("{exit}{line}{wait}"));
            assert!(printed[1].contains("\ninner\n"), "{}", printed[1]);
        }
    }
}

/// The first job starts a `run` that would close a circle, and kills it.
#[test]
fn a_wait_that_was_killed_refuses_nobody() {
    let e = Env::new("killed");
    let [both, killed] = ["both", "killed"].map(|n| e.home.join(n));
    let queued = e.home.join("queued");
    let first = e.submit(
        "test",
        &format!(
            "{}; {QRUN} run -g gpu -- true & {}; kill -9 $!; wait $!; touch {}; sleep 1",
            until(&both),
            until(&queued),
            killed.display()
        ),
    );
    let second = format!("{}; {QRUN} run -g test -- echo inner", until(&killed));
    let second = e.submit("gpu", &second);
    e.wait_for_state(&first, "Running");
    e.wait_for_state(&second, "Running");
    std::fs::write(both, "").unwrap();
    e.wait_for_state("2", "Queued");
    std::fs::write(queued, "").unwrap();
    let printed = e.all_printed(&[&second]);
    assert!(printed[0].contains("\ninner\n"), "{}", printed[0]);
}

#[test]
fn a_run_that_gets_the_second_place_of_a_group_is_not_refused() {
    let e = Env::new("place");
    e.set_limits("test = 2");
    let [both, waits] = ["both", "waits"].map(|n| e.home.join(n));
    let run = format!("{QRUN} run -g");
    let first = e.submit("test", &format!("{}; {run} gpu -- true", until(&both)));
    let second = format!("{}; {run} test -- echo inner", until(&waits));
    let second = e.submit("gpu", &second);
    e.wait_for_state(&first, "Running");
    e.wait_for_state(&second, "Running");
    std::fs::write(both, "").unwrap();
    e.wait_for_state("2", "Queued");
    std::fs::write(waits, "").unwrap();
    let printed = e.all_printed(&[&second, &first]);
    assert!(printed[0].contains("\ninner\n"), "{}", printed[0]);
}

/// What `cancel` of a job prints that waited for these unfinished tasks: their ids, states and commands.
fn cancelled(id: &str, left: &[(&str, &str, &str)]) -> String {
    let line = |(id, state, command): &(&str, &str, &str)| {
        format!(
            "qrun: task {id}, which it waited for, is still {state} (qrun cancel {id} ends it): \
             {command}\n"
        )
    };
    format!("qrun: cancelled task {id}\n") + &left.iter().map(line).collect::<String>()
}

#[test]
fn cancel_names_a_running_job_that_the_cancelled_one_waited_for() {
    let e = Env::new("left1");
    let (go, script) = (e.home.join("go"), e.home.join("build.sh"));
    std::fs::write(&script, format!("{}\necho inner", until(&go))).unwrap();
    // In a directory of its own, so that the command is short enough to be shown whole.
    let home = e.home.display();
    let outer = format!("cd {home}; {QRUN} run -g gpu -- sh build.sh; sleep 60");
    let outer = e.submit("test", &outer);
    e.wait_for_state("1", "Running");

    let o = e.qrun(&["cancel", &outer]);
    assert_eq!(o.status.code(), Some(0), "{}", err(&o));
    let left = [("1", "running", "sh build.sh")];
    assert_eq!(out(&o), cancelled(&outer, &left));
    assert_eq!(e.task_state("1").as_deref(), Some("Running"));
    std::fs::write(go, "").unwrap();
    assert_eq!(e.printed("1"), "inner\n");
}

/// The cancelled job waits for two: for one that somebody else has queued, and for its own behind it.
#[test]
fn cancel_names_a_queued_job_that_the_cancelled_one_waited_for() {
    let e = Env::new("left2");
    let go = e.home.join("go");
    let first = e.submit("gpu", &until(&go));
    let outer = format!("{QRUN} wait {first} & {QRUN} run -g gpu -- echo inner; sleep 60");
    let outer = e.submit("test", &outer);
    e.wait_for_state("2", "Queued");
    let waits = || std::fs::read_dir(e.daemon_file("waits")).map_or(0, |d| d.count());
    assert!(within_10s(|| waits() == 2), "{} waits", waits());

    let o = e.qrun(&["cancel", &outer]);
    assert_eq!(o.status.code(), Some(0), "{}", err(&o));
    let command = format!("sh -c '{}'", until(&go));
    let command = match command.char_indices().nth(60) {
        Some(_) => command.chars().take(59).collect::<String>() + "…",
        None => command,
    };
    let left = [
        (first.as_str(), "running", command.as_str()),
        ("2", "queued", "echo inner"),
    ];
    assert_eq!(out(&o), cancelled(&outer, &left));
    std::fs::write(go, "").unwrap();
    assert_eq!(e.printed("2"), "inner\n");
    assert_eq!(e.printed(&first), "");
}

/// One handed over with `submit`, and one that has ended.
#[test]
fn cancel_does_not_name_a_job_that_the_cancelled_one_did_not_wait_for() {
    let e = Env::new("left3");
    let [go, ready] = ["go", "ready"].map(|n| e.home.join(n));
    let outer = format!(
        "{QRUN} run -g gpu -- true; {QRUN} submit -g gpu -- sh -c \"{}; echo inner\"; touch {}; \
         sleep 60",
        until(&go),
        ready.display()
    );
    let outer = e.submit("test", &outer);
    assert!(within_10s(|| ready.exists()), "the job has queued nothing");

    let o = e.qrun(&["cancel", &outer]);
    assert_eq!(o.status.code(), Some(0), "{}", err(&o));
    assert_eq!(out(&o), cancelled(&outer, &[]));
    std::fs::write(go, "").unwrap();
    assert_eq!(e.printed("2"), "inner\n");
}

/// The daemon dies while a job waits for one that is queued behind another.
#[test]
fn a_crash_ends_a_job_but_not_the_queued_one_that_it_waited_for() {
    let e = Env::new("left4");
    let first = e.submit("gpu", "sleep 60");
    let outer = e.submit("test", &format!("{QRUN} run -g gpu -- echo inner"));
    e.wait_for_state(&first, "Running");
    e.wait_for_state("2", "Queued");
    e.crash();
    e.assert_wait(&outer, 137, KILLED);
    e.assert_wait(&first, 137, KILLED);
    e.assert_wait("2", 0, "\ninner\n");
}

#[test]
fn a_bad_directory_is_one_line_and_queues_nothing() {
    let e = Env::new("baddir");
    let (file, closed) = (e.home.join("file"), e.home.join("closed"));
    std::fs::write(&file, "").unwrap();
    std::fs::create_dir(&closed).unwrap();
    // It may be listed, but not entered.
    std::fs::set_permissions(&closed, PermissionsExt::from_mode(0o600)).unwrap();
    for command in ["run", "submit"] {
        for (dir, why) in [
            (&e.home.join("missing"), "No such file or directory"),
            (&file, "Not a directory"),
            (&closed, "Permission denied"),
        ] {
            let dir = dir.to_str().unwrap();
            let o = e.qrun(&[command, "-g", "test", "-C", dir, "--", "true"]);
            assert_one_error_line(&o, 125);
            let line = format!("qrun: bad directory {dir}: {why} (");
            assert!(err(&o).starts_with(&line), "{command}: {}", err(&o));
        }
    }
    let first = e.submit("test", "true");
    assert_eq!(first, "0", "something was queued before");
}

/// One directory is deleted while the jobs are queued, as happens to a git worktree, and in the place
/// of the other there is a file.
#[test]
fn a_job_that_never_started_is_not_reported_as_failed() {
    let e = Env::new("nostart");
    let home = e.home.canonicalize().unwrap();
    let (deleted, replaced, go) = (home.join("a"), home.join("b"), home.join("go"));
    std::fs::create_dir(&deleted).unwrap();
    std::fs::create_dir(&replaced).unwrap();
    e.submit("test", &until(&go));

    let mut c = e.command();
    c.args(["run", "-g", "test", "-C"]).arg(&deleted);
    c.args(["--", "true"]);
    let run = Background::start(c);
    let queued = || e.state()["tasks"].as_object().unwrap().len() == 2;
    assert!(within_10s(queued), "the run has queued nothing");
    let dir = replaced.to_str().unwrap();
    let o = e.qrun(&["submit", "-g", "test", "-C", dir, "--", "true"]);
    assert_eq!((out(&o).as_str(), o.status.code()), ("2\n", Some(0)));
    // Leaves an empty log, which must not survive.
    assert_eq!(e.qrun(&["log", "2"]).status.code(), Some(0));

    std::fs::remove_dir(&deleted).unwrap();
    std::fs::remove_dir(&replaced).unwrap();
    std::fs::write(&replaced, "").unwrap();
    std::fs::write(&go, "").unwrap();
    let run = run.output_within_10s();
    e.wait_for_state("2", "Done");
    let no_log = || {
        let o = e.qrun(&["log", "2"]);
        assert_one_error_line(&o, 125);
        assert_eq!(err(&o), "qrun: no log for task 2\n");
    };
    no_log();
    let wait = e.qrun(&["wait", "2"]);

    for (id, o, dir, why) in [
        ("1", run, &deleted, "No such file or directory"),
        ("2", wait, &replaced, "Not a directory"),
    ] {
        assert_eq!(o.status.code(), Some(125), "{}{}", out(&o), err(&o));
        let reason = format!("cannot start in {}: {why}", dir.display());
        let report = out(&o);
        let start =
            format!("qrun: task {id} {reason}\nqrun: task {id} not started (exit 125), waited ");
        let waited = report.strip_prefix(&start).expect(&report);
        let waited = waited.strip_suffix("s, ran 0s, no log\n").expect(&report);
        assert!(waited.parse::<f64>().is_ok(), "{report}");

        let result = &e.results(id)[0];
        assert_eq!(result["result"], "not started");
        assert_eq!(result["exit"], 125);
        assert_eq!(result["reason"], *reason);
        assert_eq!(result["log"], Value::Null);
        let later = e
            .command()
            .env("TZ", "UTC")
            .args(["wait", id])
            .output_in_time();
        assert_eq!(later.status.code(), Some(125), "{}", err(&later));
        assert_eq!(out(&later), saved_line(result, "UTC", "true") + &report);
    }
    no_log();
}

/// The shell that starts a job is not looked up in the `PATH` of the caller, which the job still gets.
#[test]
fn a_job_starts_when_the_path_of_the_caller_holds_no_sh() {
    let e = Env::new("nosh");
    assert_eq!(e.qrun(&["status"]).status.code(), Some(0));
    let run = |cmd: &[&str]| {
        let mut c = e.command();
        c.env("PATH", "/nonexistent")
            .args(["run", "-g", "test", "--"]);
        c.args(cmd).output_in_time()
    };
    for (cmd, printed) in [
        (&["/bin/echo", "hi"][..], "hi"),
        (&["/bin/sh", "-c", "echo \"$PATH\""], "/nonexistent"),
    ] {
        let o = run(cmd);
        assert_eq!(o.status.code(), Some(0), "{}{}", out(&o), err(&o));
        let start = format!("qrun: 1 line\n{printed}\nqrun: task ");
        assert!(out(&o).starts_with(&start), "{}", out(&o));
    }
}

/// What only the tests of a queue or a result that cannot be saved need. A directory in the place of a
/// file stops root as well.
impl Env {
    fn block_queue(&self) -> Blocked {
        Blocked::new(self.daemon_file("state.json.partial"))
    }

    /// Why the daemon refuses something while its queue is blocked.
    fn cannot_save(&self) -> String {
        let dir = self.home.join("daemon");
        format!(
            "the daemon cannot write to {} (is the disk full?)",
            dir.display()
        )
    }

    /// The daemon's file with the output of a task.
    fn daemon_output(&self, id: &str) -> PathBuf {
        let state = self.state();
        let mut tasks = state["tasks"].as_object().unwrap().iter();
        let (pueue_id, _) = tasks.find(|(_, t)| number(t) == id).unwrap();
        self.daemon_file("task_logs")
            .join(format!("{pueue_id}.log"))
    }

    /// Checks the line about a task that has ended with `code` and whose log cannot be saved.
    fn assert_says_unsaved(&self, line: &str, id: &str, code: i32) {
        assert_eq!(line.lines().count(), 1, "{line}");
        let start = format!(
            "qrun: task {id} has run and ended (exit {code}), but its log is not saved: cannot write {}",
            self.home.join("logs").display()
        );
        assert!(line.starts_with(&start), "{line}");
        let output = self.daemon_output(id);
        let place = format!("the output is in {}, and qrun wait {id} ", output.display());
        assert!(line.contains(&place), "{line}");
        assert!(line.contains("do not run it again"), "{line}");
    }

    /// A script that ends as soon as the file `name` is there.
    fn until(&self, name: &str) -> String {
        let file = self.home.join(name);
        format!("until [ -e \"{}\" ]; do sleep 0.05; done", file.display())
    }

    fn make(&self, name: &str) {
        std::fs::write(self.home.join(name), "").unwrap();
    }

    fn lines(&self, name: &str) -> usize {
        let text = std::fs::read_to_string(self.home.join(name));
        text.unwrap_or_default().lines().count()
    }

    /// Where the log of a task that the daemon holds is going to be saved.
    fn future_log(&self, id: &str) -> PathBuf {
        let state = self.state();
        let mut tasks = state["tasks"].as_object().unwrap().values();
        let task = tasks.find(|t| number(t) == id).unwrap();
        let created: chrono::DateTime<chrono::Utc> =
            task["created_at"].as_str().unwrap().parse().unwrap();
        let time = created.format("%Y%m%d-%H%M%S%.6f");
        self.home.join("logs").join(format!("{time}Z-{id}.log"))
    }
}

/// A file that cannot be written until this is dropped.
struct Blocked(PathBuf);

impl Blocked {
    fn new(path: PathBuf) -> Blocked {
        std::fs::create_dir_all(&path).unwrap();
        Blocked(path)
    }
}

impl Drop for Blocked {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir(&self.0);
    }
}

/// Runs a job that ends with `code` while the queue cannot be saved, beside another one that runs and one
/// that is queued. `before` is called once both run. Returns the environment and the three ids.
fn end_unsaved(name: &str, code: i32, before: impl FnOnce(&Env)) -> (Env, [String; 3]) {
    let e = Env::new(name);
    // They say themselves that they run, and so that they are recorded.
    let began = ["began", "began2"].map(|name| e.home.join(name));
    let [began_ends, began_runs] = began.each_ref().map(|f| format!(": >'{}'", f.display()));
    let script = format!("echo end; {began_ends}; {}; exit {code}", e.until("go"));
    let ends = e.submit("test", &script);
    let runs = e.submit("other", &format!("{began_runs}; sleep 60; true"));
    let ran = e.home.join("ran");
    let queued = e.submit("test", &format!("echo x >>'{}'; exit 5", ran.display()));
    let run = || began.iter().all(|f| f.exists());
    assert!(within_10s(run), "the jobs do not run");
    // The daemon saves the queue after the start of a job, and must be done with that before it is kept from it.
    e.wait_for_state(&ends, "Running");
    e.wait_for_state(&runs, "Running");
    before(&e);
    let blocked = e.block_queue();
    let pid = e.daemon_pid().unwrap();
    e.make("go");
    assert!(within_10s(|| process(&pid).is_none()), "the daemon goes on");
    // No result is made up while it is not known.
    let o = e.qrun(&["wait", &ends]);
    assert_one_error_line(&o, 125);
    assert!(err(&o).contains("Failed to save state"), "{}", err(&o));
    drop(blocked);
    (e, [ends, runs, queued])
}

#[test]
fn a_job_that_ended_while_the_queue_could_not_be_saved_keeps_its_result() {
    for (code, text) in [(0, " ok (exit 0), "), (7, " failed (exit 7), ")] {
        let (e, [ended, killed, queued]) = end_unsaved(&format!("unsaved{code}"), code, |_| ());
        let o = e.qrun(&["wait", &ended]);
        assert_eq!(o.status.code(), Some(code), "{}{}", out(&o), err(&o));
        assert!(out(&o).contains("\nend\n"), "{}", out(&o));
        assert!(out(&o).contains(text), "{}", out(&o));
        // pueue ends the others when it cannot save its queue.
        e.assert_wait(&killed, 137, KILLED);
        e.assert_wait(&queued, 5, " failed (exit 5), ");
        assert_eq!(e.lines("ran"), 1);
    }
}

#[test]
fn a_result_that_could_not_even_be_noted_is_unknown() {
    // In one step, which a file that something writes there at the same moment cannot stop.
    let forget = |e: &Env| std::fs::rename(e.daemon_file("jobs"), e.home.join("away")).unwrap();
    let (e, [ended, _, queued]) = end_unsaved("unnoted", 0, forget);
    let o = e.qrun(&["wait", &ended]);
    assert_eq!(o.status.code(), Some(125), "{}{}", out(&o), err(&o));
    let unknown = format!("\nqrun: task {ended} result unknown (exit 125), ");
    assert!(out(&o).contains(&unknown), "{}", out(&o));
    e.assert_wait(&queued, 5, " failed (exit 5), ");
    assert_eq!(e.lines("ran"), 1);
}

#[test]
fn a_job_that_was_refused_never_runs() {
    let e = Env::new("refused");
    let first = e.submit("test", &e.until("go"));
    e.wait_for_state(&first, "Running");
    let ran = e.home.join("ran").display().to_string();
    let script = format!("echo x >>'{ran}'; exit 3");
    let blocked = e.block_queue();
    let mut lines = vec![];
    for command in ["submit", "run"] {
        let mut c = e.command();
        c.args([command, "-g", "test", "--", "sh", "-c", &script]);
        let o = Background::start(c).output_within_10s();
        assert_one_error_line(&o, 125);
        assert_eq!(out(&o), "");
        lines.push(err(&o));
    }
    drop(blocked);
    let status = e.qrun(&["status", "--json"]);
    let tasks: Vec<Value> = serde_json::from_slice(&status.stdout).unwrap();
    assert_eq!(tasks.len(), 1, "{tasks:?}");
    e.make("go");
    e.assert_wait(&first, 0, " ok (exit 0), ");
    // Whoever queues it again now runs it once.
    let o = e.run(&[], &["sh", "-c", &script]);
    assert_eq!(o.status.code(), Some(3), "{}{}", out(&o), err(&o));
    assert_eq!(e.lines("ran"), 1);
    let line = format!("qrun: not queued: {}\n", e.cannot_save());
    assert_eq!(lines, [line.as_str(); 2]);
}

/// Whatever `cancel` says, the job it was given never runs after it has said `cancelled`.
#[test]
fn a_cancel_that_the_queue_cannot_save_leaves_the_task_queued() {
    let e = Env::new("unsaved");
    let first = e.submit("test", &e.until("go"));
    e.wait_for_state(&first, "Running");
    let ran = e.home.join("ran");
    let (run, id) = e.run_beside(&format!("echo x >>{}; exit 5", ran.display()));
    let blocked = e.block_queue();
    let o = e.qrun(&["cancel", &id]);
    // First, because `run` starts the next daemon as soon as this one is gone, and that one has to save.
    drop(blocked);
    e.crash();
    let told = out(&o);
    // The daemon that comes next has read the queue file.
    e.assert_wait(&first, 137, KILLED);
    let run = run.output_within_10s();
    assert_eq!(told, "", "{} runs", e.lines("ran"));
    assert_one_error_line(&o, 125);
    let why = e.cannot_save();
    let line = format!("qrun: task {id} is not cancelled, it is still queued: {why}\n");
    assert_eq!(err(&o), line);
    assert!(e.results(&id).iter().all(|r| r["result"] == "failed"));
    assert_eq!(run.status.code(), Some(5), "{}{}", out(&run), err(&run));
    assert_eq!(e.lines("ran"), 1);
}

/// The queue can be saved when `cancel` asks, and not any more when the task is removed.
#[test]
fn a_cancel_that_was_not_saved_says_that_the_job_may_run() {
    let e = Env::new("unsaved2");
    let first = e.submit("test", &e.until("go"));
    e.wait_for_state(&first, "Running");
    let ran = e.home.join("ran");
    let id = e.submit("test", &format!("echo x >>'{}'; exit 5", ran.display()));
    let partial = e.daemon_file("state.json.partial");
    let path = partial.clone();
    let called = e.before_request("Remove", move || std::fs::create_dir(path).unwrap());
    let o = e.qrun(&["cancel", &id]);
    assert!(*called.lock().unwrap());
    assert_one_error_line(&o, 125);
    let start = format!("qrun: task {id} is cancelled, but the daemon could not save that: ");
    assert!(err(&o).starts_with(&start), "{}{}", out(&o), err(&o));
    let end = "the task is queued again and runs (qrun status --json shows it)\n";
    assert!(err(&o).ends_with(end), "{}", err(&o));
    // Nobody else is told that it was cancelled either.
    assert!(e.results(&id).is_empty());
    assert_one_error_line(&e.qrun(&["wait", &id]), 125);
    // It is as `cancel` said.
    e.crash();
    std::fs::remove_dir(partial).unwrap();
    std::fs::remove_file(e.daemon_file("socket")).unwrap();
    e.assert_wait(&id, 5, " failed (exit 5), ");
    assert_eq!(e.lines("ran"), 1);
}

/// What only the tests of a queued job that is cancelled as its turn comes need.
impl Env {
    /// A job that runs until the file `go` is there, and one behind it that leaves a line in `ran` and ends
    /// with 5. Returns their ids.
    fn next_in_turn(&self) -> (String, String) {
        let first = self.submit("test", &self.until("go"));
        self.wait_for_state(&first, "Running");
        let ran = self.home.join("ran");
        let script = format!("echo x >>'{}'; echo text; exit 5", ran.display());
        (first, self.submit("test", &script))
    }

    /// The word for the state of a task in the answer of the daemon. It does not save every change.
    fn told_state(&self, id: &str) -> Option<String> {
        let o = self.qrun(&["status", "--json"]);
        let tasks: Vec<Value> = serde_json::from_slice(&o.stdout).unwrap();
        let task = tasks.iter().find(|t| t["id"].as_u64() == id.parse().ok())?;
        Some(task["state"].as_str().unwrap().to_string())
    }

    fn assert_had_ended(&self, cancel: &Output, id: &str) {
        let line = format!("qrun: task {id} had already ended, failed (exit 5)\n");
        assert_eq!(out(cancel), line, "{}", err(cancel));
        assert_eq!(cancel.status.code(), Some(0));
        self.assert_wait(id, 5, "\ntext\n");
        assert_eq!(self.lines("ran"), 1);
        let results = self.results(id);
        assert_eq!(results.len(), 1);
        assert_eq!(results[0]["result"], "failed");
    }
}

/// Its turn comes just before the daemon is told to remove it.
#[test]
fn a_job_that_is_about_to_be_removed_does_not_start() {
    let e = Env::new("turn");
    let (_, id) = e.next_in_turn();
    let (go, state) = (e.home.join("go"), e.daemon_file("state.json"));
    let called = e.before_request("Remove", move || {
        std::fs::write(go, "").unwrap();
        let done = || std::fs::read_to_string(&state).is_ok_and(|s| s.contains("\"Done\""));
        assert!(within_10s(done), "the first job goes on");
        // The daemon starts the next one within 300 ms, and this one would end at once.
        std::thread::sleep(Duration::from_millis(800));
    });
    let o = e.qrun(&["cancel", &id]);
    assert!(*called.lock().unwrap());
    assert_eq!(e.lines("ran"), 0, "{}", out(&o));
    assert_eq!(out(&o), format!("qrun: cancelled task {id}\n"));
    assert_eq!(o.status.code(), Some(0), "{}", err(&o));
    assert_eq!(e.results(&id)[0]["result"], "cancelled");
}

/// It starts and ends after `cancel` has seen it in the queue, before it is held or as soon as it is not held
/// any more.
#[test]
fn a_cancel_leaves_a_job_that_has_run_its_result() {
    for (name, kinds) in [("ran", &["Stash"][..]), ("ran2", &["Stash", "Status"])] {
        let e = Arc::new(Env::new(name));
        let (_, id) = e.next_in_turn();
        // A hook that is never called must not keep the daemon of the test running.
        let (hook_env, of_hook) = (Arc::downgrade(&e), id.clone());
        let called = e.before_last_request(kinds, move || {
            let hook_env = hook_env.upgrade().unwrap();
            // As the end of the 10 seconds would do. Of no effect on a job that is not held.
            let tasks = TaskSelection::Group("test".into());
            let enqueue_at = None;
            hook_env.ask_daemon(EnqueueRequest { tasks, enqueue_at }.into());
            hook_env.make("go");
            hook_env.wait_for_state(&of_hook, "Done");
        });
        let o = e.qrun(&["cancel", &id]);
        assert!(*called.lock().unwrap(), "{name}");
        e.assert_had_ended(&o, &id);
    }
}

/// `cancel` is stopped when the removal is on its way, for so long that the job runs before it. pueue removes
/// the job all the same, and nobody can tell what became of it.
#[test]
fn a_removal_that_comes_too_late_is_not_called_a_cancel() {
    let e = Env::new("toolate");
    let (_, id) = e.next_in_turn();
    let (to_hook, pid) = std::sync::mpsc::channel::<String>();
    let (go, state) = (e.home.join("go"), e.daemon_file("state.json"));
    let called = e.before_request("Remove", move || {
        signal(&pid.recv().unwrap(), "-STOP");
        std::fs::write(go, "").unwrap();
        let ran = || std::fs::read_to_string(&state).is_ok_and(|s| s.contains("\"Failed\""));
        // It is held for 10 seconds.
        let _ = within_10s(ran) || within_10s(ran);
    });
    let mut c = e.command();
    c.args(["cancel", &id]);
    let mut cancel = Background::start(c);
    let pid = cancel.0.as_ref().unwrap().id().to_string();
    to_hook.send(pid.clone()).unwrap();
    let removed = || within_10s(|| *called.lock().unwrap() && e.task_state(&id).is_none());
    let removed = removed() || removed();
    signal(&pid, "-CONT");
    assert!(removed, "the daemon still has it");
    let mut ended = || {
        let child = cancel.0.as_mut().unwrap();
        within_10s(|| matches!(child.try_wait(), Ok(Some(_))))
    };
    assert!(ended() || ended(), "it still runs");
    let o = cancel.output();
    assert_eq!(e.lines("ran"), 1);
    assert_one_error_line(&o, 125);
    let start = format!(
        "qrun: task {id} may have run, or may run later (then qrun status --json shows it): "
    );
    assert!(err(&o).starts_with(&start), "{}", err(&o));
    // Nobody else is told that it was cancelled either.
    assert!(e.results(&id).is_empty());
    assert_one_error_line(&e.qrun(&["wait", &id]), 125);
}

/// It dies when the job is held. The job gets its place back by itself.
#[test]
fn a_cancel_that_dies_leaves_the_job_in_its_place() {
    let e = Env::new("dies2");
    let (first, id) = e.next_in_turn();
    let next = e.submit(
        "test",
        &format!("cp '{0}/ran' '{0}/before'", e.home.display()),
    );
    let (to_hook, pid) = std::sync::mpsc::channel::<String>();
    let called = e.before_request("Remove", move || {
        signal(&pid.recv().unwrap(), "-KILL");
        // The request does not get to the daemon.
        loop {
            std::thread::park();
        }
    });
    let mut c = e.command();
    c.args(["cancel", &id]);
    let cancel = Background::start(c);
    to_hook
        .send(cancel.0.as_ref().unwrap().id().to_string())
        .unwrap();
    let o = cancel.output_within_10s();
    assert_eq!(o.status.code(), None, "{}{}", out(&o), err(&o));
    assert!(!*called.lock().unwrap());
    assert_eq!(e.told_state(&id).as_deref(), Some("stashed"));
    let queued = || within_10s(|| e.told_state(&id).as_deref() == Some("queued"));
    assert!(queued() || queued(), "it never starts");
    e.make("go");
    e.assert_wait(&first, 0, " ok (exit 0), ");
    // It had left its line before the job behind it started.
    e.assert_wait(&next, 0, " ok (exit 0), ");
    e.assert_wait(&id, 5, "\ntext\n");
    assert_eq!(e.lines("before"), 1);
    assert_eq!(e.lines("ran"), 1);
}

/// The daemon refused a job, and the command dies while it takes the job back.
#[test]
fn a_command_that_dies_while_it_takes_a_job_back_leaves_none_that_never_starts() {
    let e = Env::new("dies");
    let first = e.submit("test", &e.until("go"));
    e.wait_for_state(&first, "Running");
    let blocked = e.block_queue();
    let pid = e.home.join("pid");
    let script = format!("echo x >>'{}'; exit 4", e.home.join("ran").display());
    let of_hook = pid.clone();
    let called = e.before_last_request(&["Stash", "Status"], move || {
        signal(std::fs::read_to_string(&of_hook).unwrap().trim(), "-KILL");
    });
    let mut c = Command::new("sh");
    let submit = format!("echo $$ >'{}'; exec \"$0\" \"$@\"", pid.display());
    c.args(["-c", &submit, QRUN, "submit", "-g", "test", "--"]);
    c.args(["sh", "-c", &script]);
    c.env("QRUN_HOME", &e.home);
    c.env("QRUN_CONFIG", e.home.join("config.toml"));
    let o = Background::start(c).output_within_10s();
    assert_eq!(o.status.code(), None, "{}{}", out(&o), err(&o));
    assert!(*called.lock().unwrap());
    drop(blocked);
    e.make("go");
    let mut c = e.command();
    c.args(["run", "-g", "test", "--", "sh", "-c", &script]);
    let mut run = Background::start(c);
    let ended = |run: &mut Background| {
        let child = run.0.as_mut().unwrap();
        within_10s(|| matches!(child.try_wait(), Ok(Some(_))))
    };
    // The job is held for 10 seconds.
    assert!(ended(&mut run) || ended(&mut run), "it waits for ever");
    let o = run.output();
    assert_eq!(o.status.code(), Some(4), "{}{}", out(&o), err(&o));
    assert_eq!(e.lines("ran"), 1);
}

#[test]
fn a_cancel_that_cannot_save_the_log_names_the_jobs_left() {
    let e = Env::new("left5");
    let outer = e.submit("test", &format!("{QRUN} run -g gpu -- sleep 60; sleep 60"));
    e.wait_for_state("1", "Running");
    let blocked = Blocked::new(e.future_log(&outer).with_extension("part"));
    let o = e.qrun(&["cancel", &outer]);
    assert_eq!(o.status.code(), Some(125), "{}", err(&o));
    let left = cancelled(&outer, &[("1", "running", "sleep 60")]);
    assert_eq!(out(&o), left.split_once('\n').unwrap().1);
    e.assert_says_unsaved(&err(&o), &outer, 137);
    drop(blocked);
    e.assert_wait(&outer, 137, KILLED);
}

/// The daemon dies after the cancelled job was collected. No other one starts, because something still
/// listens in its place.
#[test]
fn a_cancel_that_loses_the_daemon_at_its_end_has_still_cancelled() {
    let e = Env::new("left6");
    let outer = e.submit("test", &format!("{QRUN} run -g gpu -- sleep 60; sleep 60"));
    e.wait_for_state("1", "Running");
    let pid = e.daemon_pid().unwrap();
    let called = e.before_last_request(&["Kill", "Remove", "Status"], move || {
        signal(&pid, "-KILL");
        within_10s(|| process(&pid).is_none());
    });
    let mut c = e.command();
    c.args(["cancel", &outer]);
    let mut cancel = Background::start(c);
    let ended = |c: &mut Background| {
        let child = c.0.as_mut().unwrap();
        within_10s(|| matches!(child.try_wait(), Ok(Some(_))))
    };
    let ended = (0..3).any(|_| ended(&mut cancel));
    let _ = std::fs::remove_file(e.daemon_file("socket"));
    assert!(ended, "cancel still runs");
    let o = cancel.output();
    assert!(*called.lock().unwrap());
    assert_eq!(out(&o), cancelled(&outer, &[]));
    assert_eq!(o.status.code(), Some(0), "{}", err(&o));
    let start = format!(
        "qrun: task 1, which task {outer} waited for, may go on: the daemon is not available: "
    );
    assert!(err(&o).starts_with(&start), "{}", err(&o));
    assert_eq!(err(&o).lines().count(), 1, "{}", err(&o));
}

/// The job is cancelled then and never ran, so nothing may say that it goes on. What answers in the place of the daemon
/// is one of another version.
#[test]
fn a_cancel_that_loses_the_daemon_after_the_removal_does_not_say_that_the_job_goes_on() {
    let e = Arc::new(Env::new("left7"));
    let (first, id) = e.next_in_turn();
    let of_hook = Arc::downgrade(&e);
    let called = e.before_last_request(&["Remove", "Status"], move || {
        let e = of_hook.upgrade().unwrap();
        e.crash();
        e.greet_with("99.0.0");
    });
    let o = e.qrun(&["cancel", &id]);
    assert!(*called.lock().unwrap());
    assert_one_error_line(&o, qrun::pueue::Error::QRUN);
    assert!(err(&o).contains("a daemon of another "), "{}", err(&o));
    assert!(!err(&o).contains("do not run its command"), "{}", err(&o));
    // The next daemon does not have it, and ends what the first job has left.
    std::fs::remove_file(e.daemon_file("socket")).unwrap();
    assert_eq!(e.qrun(&["wait", &id]).status.code(), Some(130));
    e.assert_wait(&first, 137, KILLED);
    assert_eq!(e.lines("ran"), 0);
}

/// Nobody knows then whether the task was removed. No other daemon starts, because something still listens in
/// the place of this one.
#[test]
fn a_cancel_that_loses_the_daemon_before_the_removal_keeps_the_result() {
    let e = Env::new("lost");
    // The daemon that dies does not end it.
    let first = format!("{}; sleep 60", e.note_group("a"));
    e.submit("test", &first);
    let _left = e.job_group("a");
    let id = e.submit("test", "echo hi");
    let pid = e.daemon_pid().unwrap();
    let called = e.before_request("Remove", move || {
        signal(&pid, "-KILL");
        within_10s(|| process(&pid).is_none());
    });
    let mut c = e.command();
    c.args(["cancel", &id]);
    let mut cancel = Background::start(c);
    let mut ended = || {
        let child = cancel.0.as_mut().unwrap();
        within_10s(|| matches!(child.try_wait(), Ok(Some(_))))
    };
    let ended = (0..3).any(|_| ended());
    let _ = std::fs::remove_file(e.daemon_file("socket"));
    assert!(ended, "cancel still runs");
    assert!(*called.lock().unwrap());
    assert_one_error_line(&cancel.output(), 125);
    assert_eq!(e.results(&id)[0]["result"], "cancelled");
}

/// The daemon refused it, and started it before it could be taken back.
#[test]
fn a_job_that_started_although_it_was_refused_counts_as_queued() {
    let e = Env::new("started");
    let first = e.submit("test", &e.until("go"));
    e.wait_for_state(&first, "Running");
    let blocked = e.block_queue();
    let (go, ran) = (e.home.join("go"), e.home.join("ran"));
    let script = format!("echo x >>'{}'; sleep 1; exit 4", ran.display());
    let asked = e.before_request("Stash", move || {
        drop(blocked);
        std::fs::write(go, "").unwrap();
        within_10s(|| ran.exists());
    });
    let id = e.submit("test", &script);
    assert!(*asked.lock().unwrap(), "it was not taken back");
    e.assert_wait(&id, 4, " failed (exit 4), ");
    assert_eq!(e.lines("ran"), 1);
}

/// What only the tests of a job that is taken back need.
impl Env {
    /// The daemon refuses a job that would run next, and the command that takes it back is stopped while it
    /// waits for its look at the held task. The queue can be saved again after that. `held` is called with the
    /// id of the job before the command goes on. Returns the output of the command and the id.
    fn stopped_before_the_removal(
        &self,
        script: &str,
        held: impl FnOnce(&str),
    ) -> (Output, String) {
        let first = self.submit("test", &self.until("go"));
        self.wait_for_state(&first, "Running");
        let blocked = self.block_queue();
        let (to_hook, pid) = std::sync::mpsc::channel::<String>();
        let (stopped, is_stopped) = std::sync::mpsc::channel();
        self.before_last_request(&["Stash", "Status"], move || {
            let pid = pid.recv().unwrap();
            signal(&pid, "-STOP");
            stopped.send(pid).unwrap();
        });
        let mut c = self.command();
        c.args(["submit", "-g", "test", "--", "sh", "-c", script]);
        let submit = Background::start(c);
        let pid = submit.0.as_ref().unwrap().id().to_string();
        to_hook.send(pid).unwrap();
        let pid = is_stopped.recv_timeout(Duration::from_secs(10)).unwrap();
        drop(blocked);
        self.make("go");
        let id = (first.parse::<u64>().unwrap() + 1).to_string();
        held(&id);
        signal(&pid, "-CONT");
        (submit.output_within_10s(), id)
    }

    /// Queue a job that the daemon refuses. The removal by which the command takes it back does not get to
    /// the daemon before the sender has sent something or is gone.
    fn submit_up_to_the_removal(&self, script: &str) -> (Background, std::sync::mpsc::Sender<()>) {
        let (arrived, at_removal) = std::sync::mpsc::channel();
        let (go_on, may_go_on) = std::sync::mpsc::channel();
        self.before_request("Remove", move || {
            let _ = arrived.send(());
            let _ = may_go_on.recv();
        });
        let mut c = self.command();
        c.args(["submit", "-g", "test", "--", "sh", "-c", script]);
        let submit = Background::start(c);
        let asked = at_removal.recv_timeout(Duration::from_secs(10));
        assert!(asked.is_ok(), "it is not taken back");
        (submit, go_on)
    }

    /// `wait_for_state` for a job that is held for 10 seconds first.
    fn wait_for_held(&self, id: &str, word: &str) {
        let there = || within_10s(|| self.task_state(id).as_deref() == Some(word));
        assert!(there() || there(), "task {id}: {:?}", self.task_state(id));
    }
}

#[test]
fn a_job_that_started_before_its_removal_counts_as_queued() {
    let e = Env::new("late");
    let ran = e.home.join("ran");
    let script = format!("echo x >>'{}'; {}; exit 4", ran.display(), e.until("end"));
    let (o, id) = e.stopped_before_the_removal(&script, |id| e.wait_for_held(id, "Running"));
    e.make("end");
    assert_eq!(out(&o), format!("{id}\n"), "{}", err(&o));
    assert_eq!(o.status.code(), Some(0), "{}", err(&o));
    e.assert_wait(&id, 4, " failed (exit 4), ");
    assert_eq!(e.lines("ran"), 1);
}

/// pueue would remove it all the same, with its result.
#[test]
fn a_job_that_ended_before_its_removal_counts_as_queued() {
    let e = Env::new("late2");
    let script = format!("echo x >>'{}'; exit 4", e.home.join("ran").display());
    let (o, id) = e.stopped_before_the_removal(&script, |id| e.wait_for_held(id, "Done"));
    assert_eq!(out(&o), format!("{id}\n"), "{}", err(&o));
    assert_eq!(o.status.code(), Some(0), "{}", err(&o));
    e.assert_wait(&id, 4, " failed (exit 4), ");
    assert_eq!(e.lines("ran"), 1);
}

/// The daemon refuses the removal too, because the job starts just before the daemon gets it.
#[test]
fn a_job_whose_removal_is_refused_counts_as_queued() {
    let e = Env::new("late3");
    let first = e.submit("test", &e.until("go"));
    e.wait_for_state(&first, "Running");
    let blocked = e.block_queue();
    let ran = e.home.join("ran");
    let script = format!("echo x >>'{}'; {}; exit 4", ran.display(), e.until("end"));
    let (submit, go_on) = e.submit_up_to_the_removal(&script);
    drop(blocked);
    e.make("go");
    // As the end of the 10 seconds would do.
    let tasks = TaskSelection::Group("test".into());
    let enqueue_at = None;
    e.ask_daemon(EnqueueRequest { tasks, enqueue_at }.into());
    assert!(within_10s(|| ran.exists()), "it does not start");
    go_on.send(()).unwrap();
    let o = submit.output_within_10s();
    e.make("end");
    assert_eq!(o.status.code(), Some(0), "{}", err(&o));
    e.assert_wait(out(&o).trim(), 4, " failed (exit 4), ");
    assert_eq!(e.lines("ran"), 1);
}

/// The daemon does what it was asked for, but only after the command has given up on the answer.
#[test]
fn a_removal_without_an_answer_is_not_taken_for_refused() {
    let e = Env::new("late4");
    let first = e.submit("test", &e.until("go"));
    e.wait_for_state(&first, "Running");
    let blocked = e.block_queue();
    let script = format!("echo x >>'{}'; exit 4", e.home.join("ran").display());
    let (submit, go_on) = e.submit_up_to_the_removal(&script);
    let o = submit.output_within_10s();
    drop(go_on);
    drop(blocked);
    e.make("go");
    e.assert_wait(&first, 0, " ok (exit 0), ");
    assert_one_error_line(&o, 125);
    assert!(err(&o).starts_with("qrun: not queued: "), "{}", err(&o));
    // The next job of the group has its turn after it.
    let next = e.submit("test", "exit 0");
    e.assert_wait(&next, 0, " ok (exit 0), ");
    assert_eq!(e.lines("ran"), 0);
}

/// The daemon goes away after it has started the job and could not save that. Nobody can tell what the job
/// did, and it is not started again.
#[test]
fn a_refused_job_that_is_lost_with_the_daemon_may_have_run() {
    let e = Env::new("late5");
    let first = e.submit("test", &e.until("go"));
    e.wait_for_state(&first, "Running");
    let blocked = e.block_queue();
    let pid = e.daemon_pid().unwrap();
    let asked = e.before_request("Stash", move || {
        signal(&pid, "-KILL");
        within_10s(|| process(&pid).is_none());
        drop(blocked);
    });
    let mut c = e.command();
    let script = format!("echo x >>'{}'; exit 4", e.home.join("ran").display());
    c.args(["submit", "-g", "test", "--", "sh", "-c", &script]);
    let mut submit = Background::start(c);
    assert!(
        within_10s(|| *asked.lock().unwrap()),
        "it was not taken back"
    );
    // Something else listens there as long as this file is there.
    let _ = std::fs::remove_file(e.daemon_file("socket"));
    let ended = |c: &mut Background| {
        let child = c.0.as_mut().unwrap();
        within_10s(|| matches!(child.try_wait(), Ok(Some(_))))
    };
    assert!(ended(&mut submit) || ended(&mut submit), "it still runs");
    let o = submit.output();
    assert_one_error_line(&o, 125);
    assert!(err(&o).starts_with(MAY_HAVE_RUN), "{}", err(&o));
    e.assert_wait(&first, 137, KILLED);
    assert_eq!(e.lines("ran"), 0);
}

/// Plain `status` can answer with one line without ids, if somebody else has just asked.
const MAY_HAVE_RUN: &str =
    "qrun: the job may have run, or may run later (then qrun status --json shows it): ";

/// The daemon ends because it cannot save that another job has ended, and no other one can start.
#[test]
fn a_refused_job_may_have_run_if_no_daemon_can_be_started() {
    let e = Env::new("away");
    let first = e.submit("test", &e.until("go"));
    e.wait_for_state(&first, "Running");
    let blocked = e.block_queue();
    let (pid, go, socket) = (
        e.daemon_pid().unwrap(),
        e.home.join("go"),
        e.daemon_file("socket"),
    );
    let asked = e.before_request("Stash", move || {
        std::fs::write(go, "").unwrap();
        assert!(within_10s(|| process(&pid).is_none()), "it goes on");
        // Something else listens there as long as this file is there.
        let _ = std::fs::remove_file(socket);
    });
    let o = e.qrun(&["submit", "-g", "test", "--", "true"]);
    assert!(*asked.lock().unwrap(), "it was not taken back");
    assert_one_error_line(&o, 125);
    assert!(err(&o).starts_with(MAY_HAVE_RUN), "{}", err(&o));
    let reason = "the daemon is not available: ";
    assert!(err(&o).contains(reason), "{}", err(&o));
    drop(blocked);
    e.assert_wait(&first, 0, " ok (exit 0), ");
}

/// The daemon dies before it answers the request to queue the job, so it may have started it. The next one
/// refuses the job.
#[test]
fn a_job_that_was_lost_with_the_daemon_is_not_called_not_queued() {
    let e = Env::new("lost");
    let first = e.submit("test", "true");
    e.wait_for_state(&first, "Done");
    let (arrived, at_request) = std::sync::mpsc::channel();
    let (go_on, may_go_on) = std::sync::mpsc::channel::<()>();
    e.before_request("Add", move || {
        let _ = arrived.send(());
        let _ = may_go_on.recv();
    });
    let ran = e.home.join("ran");
    let script = format!("echo x >>'{}'", ran.display());
    let mut c = e.command();
    c.args(["submit", "-g", "test", "--", "sh", "-c", &script]);
    let submit = Background::start(c);
    let asked = at_request.recv_timeout(Duration::from_secs(10));
    assert!(asked.is_ok(), "it is not queued");
    // It must not start the next daemon itself, which has to refuse the job.
    let pid = submit.0.as_ref().unwrap().id().to_string();
    signal(&pid, "-STOP");
    e.crash();
    std::fs::remove_file(e.daemon_file("socket")).unwrap();
    let mut c = e.command();
    c.arg("daemon");
    let daemon = Background::start(c);
    assert!(within_10s(|| e.daemon_file("socket").exists()));
    assert!(within_10s(|| e.daemon_pid().is_some()));
    // With a free place the job would start before it can be taken back.
    e.ask_daemon(Request::Add(AddRequest {
        command: e.until("go"),
        path: e.home.clone(),
        group: "test".into(),
        label: Some("7 qrun-1-1".into()),
        ..AddRequest::default()
    }));
    e.wait_for_state("7", "Running");
    let blocked = e.block_queue();
    drop(go_on);
    signal(&pid, "-CONT");
    let o = submit.output_within_10s();
    drop(blocked);
    e.make("go");
    e.wait_for_state("7", "Done");
    e.stop_daemon();
    daemon.output();
    assert_one_error_line(&o, 125);
    assert!(err(&o).starts_with(MAY_HAVE_RUN), "{}", err(&o));
    assert!(err(&o).contains(&e.cannot_save()), "{}", err(&o));
    // It was taken back all the same.
    assert_eq!(e.lines("ran"), 0);
}

#[test]
fn a_job_whose_group_cannot_be_saved_is_not_queued() {
    let e = Env::new("nogroup");
    assert_eq!(e.qrun(&["status"]).status.code(), Some(0));
    let _blocked = e.block_queue();
    for command in ["submit", "run"] {
        let group = format!("for-{command}");
        let o = e.qrun(&[command, "-g", &group, "--", "true"]);
        assert_one_error_line(&o, 125);
        assert_eq!(err(&o), format!("qrun: not queued: {}\n", e.cannot_save()));
    }
}

/// A command that died while it took its job back has left one that is only in the memory of the daemon.
#[test]
fn only_a_job_that_is_saved_is_attached_to() {
    let e = Env::new("memory");
    let first = e.submit("test", &e.until("go"));
    e.wait_for_state(&first, "Running");
    let home = e.home.canonicalize().unwrap();
    std::fs::write(home.join("job"), "echo x >>ran; exit 4\n").unwrap();
    let dir = home.to_str().unwrap();
    let call = |command| e.qrun(&[command, "-g", "test", "--dir", dir, "--", "sh", "job"]);
    let blocked = e.block_queue();
    let mut client = e.connect();
    let add = AddRequest {
        command: "sh job".into(),
        path: home.clone(),
        group: "test".into(),
        label: Some("7 qrun-1-1".into()),
        ..AddRequest::default()
    };
    client.send_request(Request::Add(add)).unwrap();
    let answer = client.receive_response().unwrap();
    assert!(matches!(answer, Response::Failure(_)), "{answer:?}");
    for command in ["submit", "run"] {
        let o = call(command);
        assert_one_error_line(&o, 125);
        assert!(err(&o).starts_with(MAY_HAVE_RUN), "{}", err(&o));
        assert!(err(&o).contains(&e.cannot_save()), "{}", err(&o));
    }
    // It is saved now, and is still there when that is not possible any more.
    drop(blocked);
    assert_eq!(out(&call("submit")), "7\n");
    let blocked = e.block_queue();
    let o = call("submit");
    assert_eq!(out(&o), "7\n", "{}", err(&o));
    drop(blocked);
    e.make("go");
    e.assert_wait("7", 4, " failed (exit 4), ");
    assert_eq!(e.lines("ran"), 1);
}

/// How the job ended is known, so `run` and `wait` end with its code and print its output.
#[test]
fn a_log_or_result_that_cannot_be_saved_leaves_the_task_in_the_daemon() {
    for (extension, code) in [("part", 6), ("json", 6), ("part", 0)] {
        let e = Env::new(&format!("full-{extension}"));
        assert_eq!(e.qrun(&["status"]).status.code(), Some(0));
        let script = format!("echo text; {}; exit {code}", e.until("go"));
        let (run, id) = e.run_beside(&script);
        let log = e.future_log(&id);
        let blocked = Blocked::new(log.with_extension(extension));
        e.make("go");
        let run = run.output_within_10s();
        let wait = e.wait_beside(&id).output_within_10s();
        for o in [&run, &wait] {
            assert_eq!(o.status.code(), Some(code), "{}{}", out(o), err(o));
            assert!(
                out(o).starts_with("qrun: 1 line\ntext\nqrun: task "),
                "{}",
                out(o)
            );
            assert!(out(o).contains(&format!(" (exit {code}), ")), "{}", out(o));
            // It names a file that is there.
            assert_eq!(std::fs::read(log_path(o)).unwrap(), b"text\n");
        }
        let note = format!("qrun: queued task {id} in group test\n");
        let line = err(&run).strip_prefix(&note).unwrap().to_string();
        assert_eq!(line, err(&wait));
        if extension == "part" {
            e.assert_says_unsaved(&line, &id, code);
        } else {
            assert_eq!(line.lines().count(), 1, "{line}");
            let result = log.with_extension("json");
            let why = format!("not saved: cannot write {}: ", result.display());
            assert!(line.contains(&why), "{line}");
        }
        // No second copy takes room.
        assert!(!(log.exists() && e.daemon_output(&id).exists()));
        assert_eq!(e.task_state(&id).as_deref(), Some("Done"));
        drop(blocked);
        let o = e.qrun(&["wait", &id]);
        assert_eq!(o.status.code(), Some(code), "{}{}", out(&o), err(&o));
        assert!(out(&o).contains("\ntext\n"), "{}", out(&o));
        assert_eq!(err(&o), "");
        assert_eq!(log_path(&o), log);
        assert_eq!(e.task_state(&id), None);
    }
}

#[test]
fn a_folder_for_logs_that_cannot_be_written_to_hides_no_result() {
    let e = Env::new("nologs");
    let logs = e.home.join("logs");
    std::fs::create_dir(&logs).unwrap();
    let set_mode = |m| std::fs::set_permissions(&logs, PermissionsExt::from_mode(m)).unwrap();
    set_mode(0o500);
    // Root may write there all the same.
    let writable = std::fs::write(logs.join("probe"), "").is_ok();
    let id = e.submit("test", "echo text");
    let [wait, log] = [&["wait", &id][..], &["log", &id]].map(|args| {
        assert!(within_10s(|| e.task_state(&id).as_deref() == Some("Done")));
        e.qrun(args)
    });
    set_mode(0o700);
    if writable {
        return;
    }
    assert_eq!(wait.status.code(), Some(0), "{}", err(&wait));
    assert!(out(&wait).contains("\ntext\n"), "{}", out(&wait));
    e.assert_says_unsaved(&err(&wait), &id, 0);
    // What was asked for here is the saved log.
    assert_one_error_line(&log, 125);
    assert_eq!(err(&log), err(&wait));
    e.assert_wait(&id, 0, "\ntext\n");
    assert_eq!(e.task_state(&id), None);
}

/// Deleting the file that the line names frees the room that the output takes, and the result can still be had.
#[test]
fn an_output_that_was_deleted_leaves_the_result() {
    let e = Env::new("deleted");
    let id = e.submit("test", "echo text; exit 6");
    e.wait_for_state(&id, "Done");
    let blocked = Blocked::new(e.future_log(&id).with_extension("part"));
    let o = e.qrun(&["wait", &id]);
    assert_eq!(o.status.code(), Some(6), "{}", err(&o));
    assert!(err(&o).contains("delete that file"), "{}", err(&o));
    std::fs::remove_file(log_path(&o)).unwrap();
    drop(blocked);
    e.assert_wait(&id, 6, "qrun: no output\n");
    assert_eq!(e.task_state(&id), None);
}

/// Where the first byte of a file is on the disk.
#[cfg(target_os = "macos")]
fn place_on_disk(path: &Path) -> i64 {
    let file = File::open(path).unwrap();
    // Only what was written out has a place.
    file.sync_all().unwrap();
    // SAFETY: all zeros are a valid value, and the call writes only into it.
    let (done, place) = unsafe {
        let mut place: libc::log2phys = std::mem::zeroed();
        place.l2p_contigbytes = 1;
        let done = libc::fcntl(file.as_raw_fd(), libc::F_LOG2PHYS_EXT, &mut place);
        (done, place.l2p_devoffset)
    };
    assert_ne!(done, -1, "{}", std::io::Error::last_os_error());
    place
}

/// It is moved, so it is the same file. What tells is that nothing else could take its number meanwhile: the test
/// holds it open.
#[cfg(not(target_os = "macos"))]
fn place_on_disk(path: &Path) -> u64 {
    std::os::unix::fs::MetadataExt::ino(&std::fs::metadata(path).unwrap())
}

#[test]
fn a_finished_job_is_collected_without_a_second_copy() {
    let e = Env::new("nocopy");
    for first in ["wait", "log"] {
        let id = e.submit("test", "head -c 1000000 /dev/zero | tr '\\0' x; exit 6");
        e.wait_for_state(&id, "Done");
        let output = e.daemon_output(&id);
        let held = File::open(&output).unwrap();
        let place = place_on_disk(&output);
        // The last thing it printed can be older than what is pruned.
        let week_ago = std::time::SystemTime::now() - Duration::from_secs(8 * 86400);
        held.set_modified(week_ago).unwrap();
        held.set_permissions(PermissionsExt::from_mode(0o640))
            .unwrap();
        let log = e.future_log(&id);
        let caller = ["sh", "-c", "umask 077; exec \"$@\"", "sh"];
        let o = e.qrun_under(&caller, &[first, &id]);
        let code = if first == "wait" { 6 } else { 0 };
        assert_eq!(o.status.code(), Some(code), "{}", err(&o));
        assert_eq!(place_on_disk(&log), place, "{first}");
        assert_eq!(mode(&log), 0o600, "{first}");
        assert!(!log.with_extension("part").exists());
        let o = e.qrun(&["wait", &id]);
        assert_eq!(o.status.code(), Some(6), "{first}: {}", err(&o));
        assert_eq!(std::fs::metadata(&log).unwrap().len(), 1_000_000);
        assert_eq!(e.task_state(&id), None);
        assert!(!output.exists());
    }
}

/// What the job has detached holds the daemon's file open, and prints more after the job was collected.
#[test]
fn a_saved_log_does_not_change_when_a_detached_process_goes_on_writing() {
    let e = Env::new("detlog");
    let script = format!(
        "{SETSID} sh -c 'echo $$ >{home}/writer; {}; echo more; echo x >{home}/wrote' & {}; echo text",
        e.until("go"),
        until_there(&e.home.join("writer")).replace('\'', "\""),
        home = e.home.display()
    );
    let id = e.submit_bash("test", &script);
    let o = e.qrun(&["wait", &id]);
    assert_eq!(o.status.code(), Some(0), "{}{}", out(&o), err(&o));
    let log = log_path(&o);
    let before = std::fs::read(&log).unwrap();
    let writer = std::fs::read_to_string(e.home.join("writer")).unwrap();
    let goes_on = process(writer.trim()).is_some();
    e.make("go");
    let wrote = within_10s(|| e.lines("wrote") == 1);
    assert!(goes_on && wrote, "nothing has written");
    assert_eq!(before, b"text\n");
    assert_eq!(std::fs::read(&log).unwrap(), before);
}

/// A qrun is killed after it has made the output the log, and before it has saved the result. Two others then collect
/// the job at the same time.
#[test]
fn a_log_whose_result_was_not_saved_yet_is_not_lost() {
    let e = Env::new("moved");
    // 125 is also the code of a job that did not run, which is known by its output.
    for code in [6, 125] {
        let id = e.submit("test", &format!("echo text; exit {code}"));
        e.wait_for_state(&id, "Done");
        let log = e.future_log(&id);
        let result = log.with_extension("json");
        std::fs::create_dir_all(log.parent().unwrap()).unwrap();
        // Whoever writes to it blocks, because nobody reads.
        make_pipe(&result);
        let mut killed = e.wait_beside(&id);
        let saved = within_10s(|| log.exists());
        let child = killed.0.as_mut().unwrap();
        child.kill().unwrap();
        let signal = child.wait().unwrap().signal();
        std::fs::remove_file(&result).unwrap();
        assert!(saved, "no log");
        assert_eq!(signal, Some(libc::SIGKILL));
        assert_eq!(e.task_state(&id).as_deref(), Some("Done"));
        for wait in [e.wait_beside(&id), e.wait_beside(&id)] {
            let o = wait.output();
            assert_eq!(o.status.code(), Some(code), "{}{}", out(&o), err(&o));
            assert!(out(&o).contains("\ntext\n"), "{}", out(&o));
            assert_eq!(err(&o), "");
        }
        assert_eq!(e.task_state(&id), None);
    }
}

/// The daemon removed the task and could not save that, so the next daemon has it again, without its
/// output.
#[test]
fn a_task_that_comes_back_after_it_was_collected_keeps_its_log() {
    let e = Env::new("back");
    let id = e.submit("test", "echo text; exit 6");
    e.wait_for_state(&id, "Done");
    let blocked = e.block_queue();
    e.assert_wait(&id, 6, "\ntext\n");
    e.crash();
    drop(blocked);
    assert_eq!(e.qrun(&["status"]).status.code(), Some(0));
    assert_eq!(e.task_state(&id).as_deref(), Some("Done"));
    e.assert_wait(&id, 6, "\ntext\n");
    assert_eq!(e.task_state(&id), None);
}
