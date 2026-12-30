//! The client of qrun's own daemon: typed messages over its Unix socket.
use crate::config;
use crate::fmt::one_line;
use crate::holders;
use crate::owner;
use crate::place;
use crate::sandbox::{self, Blame};
use chrono::{DateTime, Local, Utc};
use pueue_lib::error::Error as LibError;
use pueue_lib::message::{
    AddRequest, EnqueueRequest, GroupRequest, KillRequest, ParallelRequest, PauseRequest,
    StartRequest, StashRequest, TaskSelection,
};
use pueue_lib::network_blocking::protocol::{receive_bytes, send_bytes, GenericBlockingStream};
use pueue_lib::secret::read_shared_secret;
use pueue_lib::{
    BlockingClient, GroupStatus, Request, Response, TaskResult, TaskStatus, PROTOCOL_VERSION,
};
use socket2::{Domain, SockAddr, Socket, Type};
use std::collections::BTreeMap;
use std::fs::File;
use std::io::{self, ErrorKind};
use std::os::fd::OwnedFd;
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// How long the daemon may take over one answer. It needs milliseconds, so one that takes longer is
/// frozen, or on a machine so busy that the caller has to try again anyway.
const ANSWER_LIMIT: Duration = Duration::from_secs(5);

/// The versions of `pueue-lib` in a daemon that this qrun can talk to. Whoever moves the pin adds the
/// ones before it that still understand every request and whose answers can still be read.
const SPOKEN: [&str; 1] = [PROTOCOL_VERSION];

/// Whether to go on after a daemon's greeting, which is its version of `pueue-lib`.
fn speaks(greeting: &str) -> bool {
    SPOKEN.contains(&greeting)
}

/// What failed. The exit code is `Error::QRUN` for both.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Code {
    Daemon,
    Other,
}

/// A qrun failure.
#[derive(Debug)]
pub struct Error {
    pub code: Code,
    pub msg: String,
}

impl Error {
    /// The daemon cannot be started or reached.
    pub const DAEMON: Code = Code::Daemon;
    /// The exit code for every error of qrun itself, also for a wrong call.
    pub const QRUN: i32 = 125;

    pub fn daemon(reason: &str) -> Error {
        // The daemon passes on only the text of the error. The number is the same on macOS and Linux.
        let full = format!("(os error {})", libc::ENOSPC);
        let cure = match reason.contains(&full) {
            true => format!(
                "; if the output of a job filled the disk, delete it in {}: qrun wait ID still gives the result",
                config::daemon_dir().join("task_logs").display()
            ),
            false => String::new(),
        };
        Error::unavailable(reason, &cure)
    }
    /// The log is named only if there is one: often it is the reason itself that keeps it from being written.
    fn unavailable(reason: &str, cure: &str) -> Error {
        let log = config::daemon_log();
        let log = match log.exists() {
            true => format!(", log {}", log.display()),
            false => String::new(),
        };
        let reason = one_line(reason);
        Error {
            code: Error::DAEMON,
            msg: format!("qrun: the daemon is not available: {reason}{log}{cure}"),
        }
    }
    /// The error for something of the queue that the system keeps from this process.
    pub fn no_access(action: &str, path: &Path, e: &io::Error) -> Error {
        let reason = format!("cannot {action} {}: {e}", path.display());
        match sandbox::blame(e, path) {
            Blame::Other if e.kind() == ErrorKind::PermissionDenied => {
                Error::unavailable(&reason, &own_queue())
            }
            Blame::Other => Error::daemon(&reason),
            // Nothing is wrong with the daemon, as far as is known here.
            blame => Error {
                code: Error::DAEMON,
                msg: format!("qrun: {}", one_line(&sandbox::explain(&reason, blame))),
            },
        }
    }
    pub fn fail(msg: impl Into<String>) -> Error {
        Error {
            code: Code::Other,
            msg: msg.into(),
        }
    }
}

/// What to do where the files of the queue are closed to this user, as in a container whose user has no home folder.
fn own_queue() -> String {
    // The config lies in the home folder too, and one that cannot be read is an error. A missing one is none.
    let closed = |e: io::Error| e.kind() == ErrorKind::PermissionDenied;
    let config = match config::config_path() {
        Ok(p) if File::open(&p).is_err_and(closed) => ", and QRUN_CONFIG to a file in it",
        _ => "",
    };
    format!(
        "; give this user access, or set QRUN_HOME to a folder where it can write{config}: that is a queue of its own"
    )
}

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, Clone, PartialEq)]
pub enum Outcome {
    Success,
    Failed(i32),
    Killed,
    /// With the reason, on one line.
    NotStarted(String),
    /// The job ran, but nobody knows how it ended.
    Lost,
}

impl Outcome {
    pub fn exit_code(&self) -> i32 {
        match self {
            Outcome::Success => 0,
            Outcome::Failed(n) => (*n).clamp(1, 255),
            Outcome::Killed => 137,
            Outcome::NotStarted(_) | Outcome::Lost => 125,
        }
    }
    pub fn word(&self) -> &'static str {
        match self {
            Outcome::Success => "ok",
            Outcome::Failed(_) => "failed",
            Outcome::Killed => "killed",
            Outcome::NotStarted(_) => "not started",
            Outcome::Lost => "result unknown",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum State {
    Queued,
    Stashed,
    Running,
    Paused,
    Done(Outcome),
}

impl State {
    pub fn is_done(&self) -> bool {
        matches!(self, State::Done(_))
    }
    pub fn word(&self) -> &'static str {
        match self {
            State::Queued => "queued",
            State::Stashed => "stashed",
            State::Running => "running",
            State::Paused => "paused",
            State::Done(_) => "done",
        }
    }
}

/// How the mark in the label of every task of qrun starts.
pub const MARK: &str = "qrun-";
/// A task that qrun did not queue goes by this plus its id in pueue, far above the numbers that qrun
/// gives.
pub const OTHERS: u64 = 1_000_000_000;

/// The label of a task: the number that qrun gives it, then a mark by which one request to queue a
/// task finds its own. The mark starts with `MARK`.
pub fn label(id: u64, mark: &str) -> String {
    format!("{id} {mark}")
}

pub fn number(label: &str) -> Option<u64> {
    let (number, mark) = label.split_once(' ')?;
    number.parse().ok().filter(|_| mark.starts_with(MARK))
}

#[derive(Debug, Clone)]
pub struct Task {
    /// The number in the label, which is never given to another task. For a task without one, see
    /// `OTHERS`.
    pub id: u64,
    /// Only for requests to the daemon: pueue gives an id again once its task is removed.
    pueue_id: usize,
    pub group: String,
    /// Its place in the group, once it has started.
    pub worker: Option<String>,
    pub command: String,
    pub path: String,
    pub label: Option<String>,
    pub created_at: DateTime<Utc>,
    pub state: State,
    /// A stashed task does not start before this time.
    pub held_until: Option<DateTime<Utc>>,
    pub enqueued: Option<DateTime<Utc>>,
    pub start: Option<DateTime<Utc>>,
    pub end: Option<DateTime<Utc>>,
}

impl From<TaskResult> for Outcome {
    fn from(r: TaskResult) -> Outcome {
        match r {
            TaskResult::Success => Outcome::Success,
            TaskResult::Failed(n) => Outcome::Failed(n),
            TaskResult::Killed => Outcome::Killed,
            TaskResult::FailedToSpawn(text) => Outcome::NotStarted(spawn_error(&text)),
            TaskResult::DependencyFailed => {
                Outcome::NotStarted("a task that it depends on has failed".into())
            }
            TaskResult::Errored => Outcome::Lost,
        }
    }
}

/// The reason in pueue's `Failed to spawn child 0 with err: Os { code: 2, kind: NotFound, message: "No such
/// file or directory" }`. The number there is pueue's own for the task. A text of another form is kept.
fn spawn_error(text: &str) -> String {
    let message = text.split_once("message: \"");
    let message = message.and_then(|(_, rest)| rest.strip_suffix("\" }"));
    one_line(message.unwrap_or(text))
}

impl From<pueue_lib::Task> for Task {
    fn from(t: pueue_lib::Task) -> Task {
        let mut status = t.status;
        // A task that is being edited. qrun never does that, somebody else's pueue might.
        while let TaskStatus::Locked { previous_status } = status {
            status = *previous_status;
        }
        let held_until = match &status {
            // Without a time it does not start by itself.
            TaskStatus::Stashed { enqueue_at } => {
                Some(enqueue_at.map_or(DateTime::<Utc>::MAX_UTC, |t| t.with_timezone(&Utc)))
            }
            _ => None,
        };
        let (state, enqueued, start, end) = match status {
            TaskStatus::Locked { .. } | TaskStatus::Stashed { .. } => {
                (State::Stashed, None, None, None)
            }
            TaskStatus::Queued { enqueued_at } => (State::Queued, Some(enqueued_at), None, None),
            TaskStatus::Running { enqueued_at, start } => {
                (State::Running, Some(enqueued_at), Some(start), None)
            }
            TaskStatus::Paused { enqueued_at, start } => {
                (State::Paused, Some(enqueued_at), Some(start), None)
            }
            TaskStatus::Done {
                enqueued_at,
                start,
                end,
                result,
            } => (
                State::Done(result.into()),
                Some(enqueued_at),
                Some(start),
                Some(end),
            ),
        };
        let utc = |d: Option<DateTime<Local>>| d.map(|d| d.with_timezone(&Utc));
        Task {
            id: (t.label.as_deref().and_then(number)).unwrap_or(OTHERS + t.id as u64),
            pueue_id: t.id,
            group: t.group,
            worker: t.envs.get("PUEUE_WORKER_ID").cloned(),
            command: t.original_command,
            path: t.path.to_string_lossy().into_owned(),
            label: t.label,
            created_at: t.created_at.with_timezone(&Utc),
            state,
            held_until,
            enqueued: utc(enqueued),
            start: utc(start),
            end: utc(end),
        }
    }
}

/// What the daemon holds, from one answer.
#[derive(Debug)]
pub struct Snapshot {
    /// Sorted by id.
    pub tasks: Vec<Task>,
    /// The limit of each group.
    pub groups: BTreeMap<String, usize>,
    pub paused: Vec<String>,
}

impl From<pueue_lib::State> for Snapshot {
    fn from(s: pueue_lib::State) -> Snapshot {
        let paused = s
            .groups
            .iter()
            .filter(|(_, g)| g.status == GroupStatus::Paused)
            .map(|(name, _)| name.clone())
            .collect();
        let mut tasks: Vec<Task> = s.tasks.into_values().map(Task::from).collect();
        tasks.sort_by_key(|t| t.id);
        let limits = s.groups.into_iter().map(|(k, g)| (k, g.parallel_tasks));
        Snapshot {
            tasks,
            groups: limits.collect(),
            paused,
        }
    }
}

impl Snapshot {
    pub fn task(self, id: u64) -> Option<Task> {
        self.tasks.into_iter().find(|t| t.id == id)
    }

    /// How many unfinished jobs of its group come before a task. `None` if it has started, or starts at
    /// once because there are fewer of them than the limit.
    pub fn ahead(&self, t: &Task) -> Option<usize> {
        let before = |other: &&Task| match other.state {
            State::Running | State::Paused => true,
            // pueue starts them in the order of its own ids.
            State::Queued => other.pueue_id < t.pueue_id,
            // A stashed task does not start by itself.
            State::Stashed | State::Done(_) => false,
        };
        let group = self.tasks.iter().filter(|other| other.group == t.group);
        let ahead = group.filter(before).count();
        let limit = self.groups.get(&t.group).copied().unwrap_or(1);
        (t.start.is_none() && ahead >= limit).then_some(ahead)
    }
}

/// Whether the daemon answers.
pub enum Probe {
    Answers { paused: Vec<String> },
    Silent(Silence),
}

/// Why there is no answer.
pub struct Silence {
    pub reason: String,
    /// Whether something accepts connections on the daemon's socket.
    pub listens: bool,
}

/// `UnixStream::connect` with a limit. Linux lets it wait for a free place when the queue of the socket is full, and that
/// of a frozen daemon never gets one. The error is then `WouldBlock`. macOS refuses at once.
fn connect(socket: &Path) -> io::Result<UnixStream> {
    let address = SockAddr::unix(socket)?;
    let socket = Socket::new(Domain::UNIX, Type::STREAM, None)?;
    // On Linux it is also the limit for `connect`.
    socket.set_write_timeout(Some(ANSWER_LIMIT))?;
    loop {
        match socket.connect(&address) {
            // With a limit Linux does not go on by itself after a signal, such as those of Ctrl-Z and `fg`.
            Err(e) if e.kind() == ErrorKind::Interrupted => {}
            connected => return connected.map(|()| OwnedFd::from(socket).into()),
        }
    }
}

/// A connection to the daemon and its secret. pueue logs a warning of several lines for each connection
/// that ends without a request, so a failure is sorted here and not by connecting once more.
fn reach() -> Result<std::result::Result<(UnixStream, Vec<u8>), Silence>> {
    owner::check()?;
    let socket = config::daemon_socket();
    // In this order, because a new daemon has written the secret before it listens.
    let stream = connect(&socket);
    let secret = read_shared_secret(&config::daemon_dir().join("shared_secret"));
    let unread = match &secret {
        Err(LibError::IoPath { source, .. }) => Some(source),
        _ => None,
    };
    if let Some((_, e)) = denied(stream.as_ref().err(), unread) {
        return Err(e);
    }
    Ok(match (stream, secret) {
        (Ok(stream), Ok(secret)) => Ok((stream, secret)),
        // Its queue is full, so something listens.
        (Err(e), _) if e.kind() == ErrorKind::WouldBlock => Err(Silence {
            reason: silence(LibError::RawIo(e))?,
            listens: true,
        }),
        (Err(e), _) => Err(Silence {
            reason: format!("cannot connect to {}: {e}", socket.display()),
            listens: false,
        }),
        (_, Err(e)) => Err(Silence {
            reason: silence(e)?,
            listens: true,
        }),
    })
}

/// `BlockingClient::new` sets no time limit, and a daemon that hangs would block it for ever. So it is
/// made here: send the secret, get the daemon's version.
fn greet(stream: UnixStream, secret: &[u8]) -> std::result::Result<BlockingClient, LibError> {
    stream.set_read_timeout(Some(ANSWER_LIMIT))?;
    stream.set_write_timeout(Some(ANSWER_LIMIT))?;
    let mut stream: GenericBlockingStream = Box::new(stream);
    send_bytes(secret, &mut stream)?;
    let version = receive_bytes(&mut stream)?;
    Ok(BlockingClient {
        stream,
        daemon_version: String::from_utf8_lossy(&version).into_owned(),
    })
}

/// What this process is not permitted to use of a daemon, whether one runs or not: its socket or its
/// secret. Starting one would not help.
pub fn forbidden() -> Option<(Blame, Error)> {
    let connected = connect(&config::daemon_socket()).err();
    let read = File::open(config::daemon_dir().join("shared_secret")).err();
    denied(connected.as_ref(), read.as_ref())
}

/// The same from the errors of connecting to the socket and of reading the secret.
fn denied(connect: Option<&io::Error>, read: Option<&io::Error>) -> Option<(Blame, Error)> {
    let denied = |e: &&io::Error| e.kind() == ErrorKind::PermissionDenied;
    let (e, action, path) = match connect.filter(denied) {
        Some(e) => (e, "connect to", config::daemon_socket()),
        None => {
            let secret = config::daemon_dir().join("shared_secret");
            (read.filter(denied)?, "read", secret)
        }
    };
    let error = Error::no_access(action, &path, e);
    Some((sandbox::blame(e, &path), error))
}

/// Sort a failed exchange: `Ok` with the reason if the daemon is not there or went away, `Err` if it
/// is there and something else is wrong.
fn silence(e: LibError) -> Result<String> {
    match e {
        LibError::Io { source, .. } | LibError::RawIo(source) | LibError::IoPath { source, .. }
            if matches!(source.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) =>
        {
            Ok(format!("no answer within {}s", ANSWER_LIMIT.as_secs()))
        }
        LibError::Io { .. }
        | LibError::RawIo(_)
        | LibError::IoPath { .. }
        | LibError::Connection(_) => Ok(e.to_string()),
        // The text of these holds the whole answer, and with it the environment of every job.
        LibError::UnexpectedPayload(_)
        | LibError::MessageDeserialization(_)
        | LibError::EmptyPayload => Err(Error::fail("qrun: unreadable answer from the daemon")),
        e => Err(Error::fail(format!(
            "qrun: cannot ask the daemon: {}",
            one_line(&e.to_string())
        ))),
    }
}

/// Every request has a connection of its own, so a client outlives the daemon it talked to.
#[derive(Default)]
pub struct Client;

impl Client {
    pub fn new() -> Client {
        Client
    }

    /// The answer to a request, also one that refuses it, or why there is none.
    fn exchange(&self, request: Request) -> Result<std::result::Result<Response, Silence>> {
        let (stream, secret) = match reach()? {
            Ok(reached) => reached,
            Err(silence) => return Ok(Err(silence)),
        };
        let connection = greet(stream, &secret);
        if let Ok(c) = &connection {
            if !speaks(&c.daemon_version) {
                return Err(Error {
                    code: Error::DAEMON,
                    msg: format!(
                        "qrun: a daemon of another qrun version is running, which this one cannot \
                         talk to (pueue-lib {}, not {PROTOCOL_VERSION}): it ends by itself 10 \
                         minutes after its last job",
                        one_line(&c.daemon_version)
                    ),
                });
            }
        }
        let answer = connection.and_then(|mut c| {
            c.send_request(request)?;
            c.receive_response()
        });
        Ok(match answer {
            Ok(response) => Ok(response),
            Err(e) => Err(Silence {
                reason: silence(e)?,
                listens: true,
            }),
        })
    }

    fn ask(&self, request: impl Into<Request>) -> Result<Response> {
        self.exchange(request.into())?
            .map_err(|silence| Error::daemon(&silence.reason))
            .and_then(accepted)
    }

    /// `ask` for something to be done to one task. The daemon's reason for a refusal is left out: it
    /// says little, and names the task by its id in pueue.
    fn ask_about(&self, t: &Task, action: &str, request: impl Into<Request>) -> Result<()> {
        match self.exchange(request.into())? {
            Ok(Response::Failure(_)) => Err(Error::fail(format!(
                "qrun: the daemon refused to {action} task {}",
                t.id
            ))),
            Ok(_) => Ok(()),
            Err(silence) => Err(Error::daemon(&silence.reason)),
        }
    }

    pub fn probe(&self) -> Result<Probe> {
        Ok(match self.look()? {
            Ok(now) => Probe::Answers { paused: now.paused },
            Err(silence) => Probe::Silent(silence),
        })
    }

    /// What the daemon holds, or why it does not say so.
    pub fn look(&self) -> Result<std::result::Result<Snapshot, Silence>> {
        Ok(match self.exchange(Request::Status)? {
            Ok(answer) => Ok(snapshot(accepted(answer)?)?),
            Err(silence) => Err(silence),
        })
    }

    pub fn snapshot(&self) -> Result<Snapshot> {
        snapshot(self.ask(Request::Status)?)
    }

    pub fn status(&self) -> Result<Vec<Task>> {
        Ok(self.snapshot()?.tasks)
    }

    pub fn task(&self, id: u64) -> Result<Option<Task>> {
        Ok(self.snapshot()?.task(id))
    }

    /// Give a group this limit, and create the group if it is missing. Running jobs go on, also when
    /// there are more of them than the new limit.
    pub fn set_limit(&self, group: &str, limit: u32) -> Result<()> {
        let limit = limit as usize;
        let request: Request = match self.snapshot()?.groups.get(group) {
            Some(now) if *now == limit => return Ok(()),
            Some(_) => ParallelRequest {
                parallel_tasks: limit,
                group: group.to_string(),
            }
            .into(),
            None => GroupRequest::Add {
                name: group.to_string(),
                parallel_tasks: Some(limit),
            }
            .into(),
        };
        self.ask(request).map(|_| ())
    }

    /// Let a paused group start its queued jobs again.
    pub fn resume(&self, group: &str) -> Result<()> {
        let tasks = TaskSelection::Group(group.to_string());
        self.ask(StartRequest { tasks }).map(|_| ())
    }

    /// Queue a command with the environment of this process and the variable of `holders`. A variable
    /// that is not UTF-8 is left out: the message to the daemon cannot hold it.
    pub fn add(
        &self,
        group: &str,
        dir: &str,
        command: &str,
        label: &str,
        holders: String,
    ) -> Result<()> {
        self.ask(AddRequest {
            command: command.to_string(),
            path: PathBuf::from(dir),
            envs: std::env::vars_os()
                .filter_map(|(k, v)| Some((k.into_string().ok()?, v.into_string().ok()?)))
                .chain([(holders::VARIABLE.to_string(), holders)])
                .chain(place::variable(dir))
                .collect(),
            group: group.to_string(),
            label: Some(label.to_string()),
            ..AddRequest::default()
        })
        .map(|_| ())
    }

    pub fn kill(&self, t: &Task) -> Result<()> {
        let tasks = TaskSelection::TaskIds(vec![t.pueue_id]);
        let signal = None;
        self.ask_about(t, "kill", KillRequest { tasks, signal })
    }

    /// Stop the process group of a running task. It keeps its place.
    pub fn pause(&self, t: &Task) -> Result<()> {
        let tasks = TaskSelection::TaskIds(vec![t.pueue_id]);
        let wait = false;
        self.ask_about(t, "pause", PauseRequest { tasks, wait })
    }

    /// Keep a task from starting for this long. Nothing happens to one that has started. The daemon does not
    /// save this.
    pub fn stash(&self, t: &Task, time: Duration) -> Result<()> {
        let tasks = TaskSelection::TaskIds(vec![t.pueue_id]);
        let enqueue_at = Some(Local::now() + time);
        self.ask_about(t, "stash", StashRequest { tasks, enqueue_at })
    }

    /// Let a stashed task wait for its turn again. Its time in the queue counts from now. The daemon does not
    /// save this.
    pub fn enqueue(&self, t: &Task) -> Result<()> {
        let tasks = TaskSelection::TaskIds(vec![t.pueue_id]);
        let enqueue_at = None;
        self.ask_about(t, "queue", EnqueueRequest { tasks, enqueue_at })
    }

    /// Remove a task that is not running, and with it the daemon's file with its output.
    pub fn remove(&self, t: &Task) -> Result<()> {
        self.ask_about(t, "remove", Request::Remove(vec![t.pueue_id]))
    }

    /// Have the daemon save its queue. pueue has no request for that, but it saves after every removal, also
    /// one of no task. An error says why it cannot.
    pub fn save(&self) -> Result<()> {
        self.remove_all(&[])
    }

    /// `remove` for several tasks in one request. The daemon leaves out those that it cannot remove.
    pub fn remove_all(&self, tasks: &[Task]) -> Result<()> {
        let ids = tasks.iter().map(|t| t.pueue_id).collect();
        self.ask(Request::Remove(ids)).map(|_| ())
    }

    /// The daemon's file with the output of a task, or `None` if it has not been started.
    pub fn output(&self, t: &Task) -> Result<Option<File>> {
        let path = output_path(t);
        match File::open(&path) {
            Ok(f) => Ok(Some(f)),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
            Err(e) => Err(Error::fail(format!(
                "qrun: cannot read {}: {e}",
                path.display()
            ))),
        }
    }
}

/// The path of the file for `Client::output`.
pub fn output_path(t: &Task) -> PathBuf {
    pueue_lib::log::get_log_path(t.pueue_id, &config::daemon_dir())
}

/// Why the daemon refused a request, on one line. pueue calls each failure to save its queue a bug. Where it could not
/// write the file, it is none, and pueue does not say which folder it is about. Any other text stays as it is.
fn refusal(reason: &str) -> String {
    let cannot_write = [
        "Failed to save state. This is a bug: Failed to write temp file while saving state.",
        "Failed to save state. This is a bug: Failed to overwrite old state while saving state",
    ];
    if cannot_write.contains(&reason) {
        let dir = config::daemon_dir();
        return format!(
            "the daemon cannot write to {} (is the disk full?)",
            dir.display()
        );
    }
    one_line(reason)
}

/// An answer that refuses the request is an error with the daemon's reason.
fn accepted(answer: Response) -> Result<Response> {
    match answer {
        Response::Failure(reason) => Err(Error::fail(format!("qrun: {}", refusal(&reason)))),
        answer => Ok(answer),
    }
}

fn snapshot(answer: Response) -> Result<Snapshot> {
    match answer {
        Response::Status(state) => Ok(Snapshot::from(*state)),
        _ => Err(Error::fail("qrun: unexpected answer from the daemon")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, Value};
    use std::os::fd::AsRawFd;
    use std::os::unix::net::UnixListener;

    #[test]
    fn a_connection_blocks_and_is_not_inherited() {
        let path = std::env::temp_dir().join(format!("q-connect-{}", std::process::id()));
        let listener = UnixListener::bind(&path).unwrap();
        let stream = connect(&path);
        std::fs::remove_file(&path).unwrap();
        let fd = stream.as_ref().unwrap().as_raw_fd();
        // SAFETY: it only reads the flags of an open file.
        let flags = |of| unsafe { libc::fcntl(fd, of) };
        assert_eq!(flags(libc::F_GETFD) & libc::FD_CLOEXEC, libc::FD_CLOEXEC);
        assert_eq!(flags(libc::F_GETFL) & libc::O_NONBLOCK, 0);
        drop(listener);
    }

    fn task(id: u64, group: &str, command: &str, status: Value) -> Value {
        json!({"id": id, "created_at": "2026-12-18T20:00:00Z", "original_command": command,
               "command": "aliased", "path": "/tmp", "envs": {}, "group": group,
               "dependencies": [], "priority": 0, "label": null, "status": status})
    }

    fn sample() -> Snapshot {
        let done = |result: Value| {
            json!({"Done": {"enqueued_at": "2026-12-18T20:00:00Z", "start": "2026-12-18T20:00:10Z",
                            "end": "2026-12-18T20:00:12Z", "result": result}})
        };
        let queued = json!({"Queued": {"enqueued_at": "2026-12-18T21:00:00Z"}});
        let locked = json!({"Locked": {"previous_status": queued}});
        let state: pueue_lib::State = serde_json::from_value(json!({
            "tasks": {
                "10": task(10, "heavy", "sleep 5", queued),
                "1": task(1, "gpu", "false", done(json!({"Failed": 3}))),
                "2": task(2, "gpu", "true", done(json!("Success"))),
                "3": task(3, "gpu", "true", done(json!("Killed"))),
                "4": task(4, "gpu", "true", done(json!({"FailedToSpawn": "no such dir"}))),
                "5": task(5, "gpu", "true", locked),
            },
            "groups": {
                "default": {"status": "Running", "parallel_tasks": 1},
                "gpu": {"status": "Paused", "parallel_tasks": 1},
                "heavy": {"status": "Paused", "parallel_tasks": 2},
            }
        }))
        .unwrap();
        Snapshot::from(state)
    }

    #[test]
    fn tasks_are_sorted_and_keep_their_details() {
        let tasks = sample().tasks;
        assert_eq!(
            tasks.iter().map(|t| t.id).collect::<Vec<_>>(),
            [1, 2, 3, 4, 5, 10].map(|id| OTHERS + id)
        );
        assert_eq!(tasks[0].state, State::Done(Outcome::Failed(3)));
        assert_eq!(tasks[1].state, State::Done(Outcome::Success));
        assert_eq!(tasks[2].state, State::Done(Outcome::Killed));
        let not_started = Outcome::NotStarted("no such dir".into());
        assert_eq!(tasks[3].state, State::Done(not_started));
        assert_eq!(tasks[4].state, State::Queued);
        assert_eq!(tasks[5].state, State::Queued);
        assert_eq!(tasks[0].group, "gpu");
        assert_eq!(tasks[0].command, "false");
        let secs = (tasks[0].end.unwrap() - tasks[0].start.unwrap()).num_seconds();
        assert_eq!(secs, 2);
    }

    #[test]
    fn a_task_goes_by_the_number_in_its_label() {
        assert_eq!(number(&label(12, "qrun-34-56")), Some(12));
        // As qrun labelled its tasks before they had numbers, and as somebody else may.
        for other in ["qrun-34-56", "nightly build", "90 nightly", "90"] {
            assert_eq!(number(other), None, "{other}");
        }
    }

    #[test]
    fn finds_groups_and_the_paused_ones() {
        let s = sample();
        let groups = [("default", 1), ("gpu", 1), ("heavy", 2)];
        assert_eq!(s.groups, groups.map(|(g, n)| (g.to_string(), n)).into());
        assert_eq!(s.paused, ["gpu", "heavy"]);
    }

    #[test]
    fn ahead_are_the_unfinished_jobs_of_the_group_that_come_first() {
        let at = "2026-12-18T20:00:00Z";
        let done =
            json!({"Done": {"enqueued_at": at, "start": at, "end": at, "result": "Success"}});
        let queued = json!({"Queued": {"enqueued_at": at}});
        let ahead = |limit: usize| {
            let state: pueue_lib::State = serde_json::from_value(json!({
                "tasks": {
                    "0": task(0, "gpu", "a", done.clone()),
                    "1": task(1, "gpu", "b", json!({"Stashed": {"enqueue_at": null}})),
                    "2": task(2, "gpu", "c", json!({"Running": {"enqueued_at": at, "start": at}})),
                    "3": task(3, "heavy", "d", queued.clone()),
                    "4": task(4, "gpu", "e", queued.clone()),
                    "5": task(5, "gpu", "f", queued.clone()),
                    "6": task(6, "gpu", "g", json!({"Paused": {"enqueued_at": at, "start": at}})),
                },
                "groups": {
                    "gpu": {"status": "Running", "parallel_tasks": limit},
                    "heavy": {"status": "Running", "parallel_tasks": 1},
                }
            }))
            .unwrap();
            let now = Snapshot::from(state);
            [2, 3, 4, 5, 6].map(|i| now.ahead(&now.tasks[i]))
        };
        assert_eq!(ahead(1), [None, None, Some(2), Some(3), None]);
        assert_eq!(ahead(2), [None, None, Some(2), Some(3), None]);
        assert_eq!(ahead(3), [None, None, None, Some(3), None]);
        assert_eq!(ahead(4), [None; 5]);
    }

    #[test]
    fn only_a_daemon_with_a_known_version_is_spoken_to() {
        assert!(speaks(PROTOCOL_VERSION));
        for other in ["", "0.31.0", "99.0.0", &format!("{PROTOCOL_VERSION}.1")] {
            assert!(!speaks(other), "{other}");
        }
    }

    #[test]
    fn every_result_has_a_word_and_an_exit_code() {
        for (result, word, code) in [
            (TaskResult::Success, "ok", 0),
            (TaskResult::Failed(3), "failed", 3),
            (TaskResult::Failed(0), "failed", 1),
            (TaskResult::Killed, "killed", 137),
            (TaskResult::FailedToSpawn("".into()), "not started", 125),
            (TaskResult::DependencyFailed, "not started", 125),
            (TaskResult::Errored, "result unknown", 125),
        ] {
            let outcome = Outcome::from(result);
            assert_eq!((outcome.word(), outcome.exit_code()), (word, code));
        }
    }

    #[test]
    fn the_reason_of_a_failed_start_is_taken_out_of_the_text_of_pueue() {
        let text = "Failed to spawn child 0 with err: \
                    Os { code: 20, kind: NotADirectory, message: \"Not a directory\" }";
        assert_eq!(spawn_error(text), "Not a directory");
        assert_eq!(spawn_error("something\nelse"), "something, else");
    }

    /// These are the words of pueue 4.0.5, in `ok_or_failure_message` and `InternalState::save`.
    #[test]
    fn only_a_queue_file_that_cannot_be_written_is_no_bug() {
        let bug = "Failed to save state. This is a bug: ";
        for why in [
            "Failed to write temp file while saving state.",
            "Failed to overwrite old state while saving state",
        ] {
            let text = refusal(&format!("{bug}{why}"));
            let dir = config::daemon_dir();
            let line = format!(
                "the daemon cannot write to {} (is the disk full?)",
                dir.display()
            );
            assert_eq!(text, line);
        }
        let other = format!("{bug}Failed to serialize state:");
        assert_eq!(refusal(&other), other);
        assert_eq!(refusal("a\nb"), "a, b");
    }

    #[test]
    fn a_daemon_that_finds_the_disk_full_says_what_to_delete() {
        let msg = |code| Error::daemon(&format!("x: {}", io::Error::from_raw_os_error(code))).msg;
        let full = msg(libc::ENOSPC);
        assert!(full.contains("delete it in "), "{full}");
        assert!(full.contains("/task_logs: qrun wait ID "), "{full}");
        let other = msg(libc::EACCES);
        assert!(!other.contains("delete it in "), "{other}");
    }

    #[test]
    fn only_a_daemon_that_is_not_there_is_silent() {
        let io = |kind: ErrorKind| LibError::RawIo(kind.into());
        assert_eq!(
            silence(io(ErrorKind::WouldBlock)).unwrap(),
            "no answer within 5s"
        );
        assert!(silence(io(ErrorKind::ConnectionRefused)).is_ok());
        assert!(silence(LibError::Connection("went away".into())).is_ok());
        let secret = LibError::MessageDeserialization("SECRET=1".into());
        let e = silence(secret).unwrap_err();
        assert_eq!(e.code, Code::Other);
        assert_eq!(e.msg, "qrun: unreadable answer from the daemon");
    }
}
