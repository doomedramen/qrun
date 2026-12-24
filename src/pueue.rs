//! Thin wrapper over the `pueue` CLI and its `--json` output, pointed at qrun's own daemon.
use crate::config;
use crate::fmt::one_line;
use chrono::{DateTime, Utc};
use serde_json::Value;
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::process::{Command, Output};

/// A qrun failure with the process exit code to use.
#[derive(Debug)]
pub struct Error {
    pub code: i32,
    pub msg: String,
}

impl Error {
    /// The exit code for a daemon that cannot be started or reached.
    pub const DAEMON: i32 = 2;

    pub fn daemon(reason: &str) -> Error {
        Error {
            code: Error::DAEMON,
            msg: format!(
                "qrun: the daemon is not available: {}, log {}",
                one_line(reason),
                config::daemon_log().display()
            ),
        }
    }
    pub fn fail(msg: impl Into<String>) -> Error {
        Error {
            code: 125,
            msg: msg.into(),
        }
    }
}

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, Clone, PartialEq)]
pub enum Outcome {
    Success,
    Failed(i32),
    Killed,
    Other(String),
}

impl Outcome {
    pub fn exit_code(&self) -> i32 {
        match self {
            Outcome::Success => 0,
            Outcome::Failed(n) => (*n).clamp(1, 255),
            Outcome::Killed => 137,
            Outcome::Other(_) => 1,
        }
    }
    pub fn word(&self) -> &'static str {
        match self {
            Outcome::Success => "ok",
            Outcome::Failed(_) => "failed",
            Outcome::Killed => "killed",
            Outcome::Other(_) => "error",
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

#[derive(Debug, Clone)]
pub struct Task {
    pub id: u64,
    pub group: String,
    pub command: String,
    pub path: String,
    pub created_at: String,
    pub state: State,
    pub enqueued: Option<DateTime<Utc>>,
    pub start: Option<DateTime<Utc>>,
    pub end: Option<DateTime<Utc>>,
}

fn time(v: &Value, key: &str) -> Option<DateTime<Utc>> {
    v.get(key)?
        .as_str()
        .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
        .map(|d| d.with_timezone(&Utc))
}

fn outcome(v: &Value) -> Outcome {
    match v {
        Value::String(s) if s == "Success" => Outcome::Success,
        Value::String(s) if s == "Killed" => Outcome::Killed,
        Value::String(s) => Outcome::Other(s.clone()),
        Value::Object(m) => match m.iter().next() {
            Some((k, n)) if k == "Failed" => Outcome::Failed(n.as_i64().unwrap_or(1) as i32),
            Some((k, _)) => Outcome::Other(k.clone()),
            None => Outcome::Other("unknown".into()),
        },
        _ => Outcome::Other("unknown".into()),
    }
}

fn parse_task(t: &Value) -> Option<Task> {
    let (name, body) = match t.get("status")? {
        Value::String(s) => (s.clone(), Value::Null),
        Value::Object(m) => {
            let (k, v) = m.iter().next()?;
            (k.clone(), v.clone())
        }
        _ => return None,
    };
    let state = match name.as_str() {
        "Queued" => State::Queued,
        "Stashed" => State::Stashed,
        "Running" => State::Running,
        "Paused" => State::Paused,
        "Done" => State::Done(outcome(body.get("result").unwrap_or(&Value::Null))),
        _ => return None,
    };
    Some(Task {
        id: t.get("id")?.as_u64()?,
        group: t.get("group")?.as_str()?.to_string(),
        command: t
            .get("original_command")
            .or(t.get("command"))?
            .as_str()?
            .to_string(),
        path: t
            .get("path")
            .and_then(|p| p.as_str())
            .unwrap_or("")
            .to_string(),
        created_at: t.get("created_at")?.as_str()?.to_string(),
        state,
        enqueued: time(&body, "enqueued_at"),
        start: time(&body, "start"),
        end: time(&body, "end"),
    })
}

/// Parse the output of `pueue status --json` into tasks, sorted by id.
pub fn parse_tasks(status: &Value) -> Vec<Task> {
    let mut tasks: Vec<Task> = status
        .get("tasks")
        .and_then(|t| t.as_object())
        .map(|m| m.values().filter_map(parse_task).collect())
        .unwrap_or_default();
    tasks.sort_by_key(|t| t.id);
    tasks
}

/// Pull the output text out of `pueue log ID --full --json`.
pub fn parse_log_output(log: &Value, id: u64) -> Option<String> {
    log.get(id.to_string())?
        .get("output")?
        .as_str()
        .map(String::from)
}

/// Names of the paused groups in the output of `pueue status --json`.
pub fn parse_paused_groups(status: &Value) -> Vec<String> {
    status
        .get("groups")
        .and_then(|g| g.as_object())
        .map(|m| {
            m.iter()
                .filter(|(_, g)| g.get("status").and_then(Value::as_str) == Some("Paused"))
                .map(|(name, _)| name.clone())
                .collect()
        })
        .unwrap_or_default()
}

/// Whether the daemon answers.
pub enum Probe {
    Answers { paused: Vec<String> },
    Silent(String),
}

pub struct Client {
    bin: String,
    config: PathBuf,
}

impl Client {
    pub fn new() -> Client {
        let bin = std::env::var("QRUN_PUEUE").unwrap_or_else(|_| {
            let mut found = "pueue".to_string();
            if which("pueue").is_none() {
                for p in ["/opt/homebrew/bin/pueue", "/usr/local/bin/pueue"] {
                    if std::path::Path::new(p).exists() {
                        found = p.to_string();
                        break;
                    }
                }
            }
            found
        });
        Client {
            bin,
            config: config::daemon_config(),
        }
    }

    fn exec(&self, args: &[&str]) -> Result<Output> {
        let mut cmd = Command::new(&self.bin);
        cmd.arg("-c").arg(&self.config).args(args);
        cmd.output().map_err(|e| {
            if e.kind() == std::io::ErrorKind::NotFound {
                Error {
                    code: Error::DAEMON,
                    msg: "qrun: the program pueue is not installed; fix: brew install pueue".into(),
                }
            } else {
                Error::fail(format!("qrun: cannot run pueue: {e}"))
            }
        })
    }

    /// Why nothing listens on the daemon's socket, if that is so.
    pub fn unreachable(&self) -> Option<String> {
        let socket = config::daemon_socket();
        let e = UnixStream::connect(&socket).err()?;
        Some(format!("cannot connect to {}: {e}", socket.display()))
    }

    /// Run a pueue command and return stdout, failing with pueue's message.
    pub fn run(&self, args: &[&str]) -> Result<String> {
        let out = self.exec(args)?;
        if out.status.success() {
            return Ok(String::from_utf8_lossy(&out.stdout).into_owned());
        }
        if let Some(reason) = self.unreachable() {
            return Err(Error::daemon(&reason));
        }
        let text = if out.stderr.trim_ascii().is_empty() {
            &out.stdout
        } else {
            &out.stderr
        };
        Err(Error::fail(format!(
            "qrun: pueue {}: {}",
            one_line(&args.join(" ")),
            one_line(&String::from_utf8_lossy(text))
        )))
    }

    /// The answer to `pueue status --json`, or why there is none.
    fn ask_status(&self) -> Result<std::result::Result<Value, String>> {
        let out = self.exec(&["status", "--json"])?;
        if !out.status.success() {
            let reason = self
                .unreachable()
                .unwrap_or_else(|| String::from_utf8_lossy(&out.stderr).into_owned());
            return Ok(Err(reason));
        }
        serde_json::from_slice(&out.stdout)
            .map(Ok)
            .map_err(|e| Error::fail(format!("qrun: unreadable pueue status: {e}")))
    }

    pub fn probe(&self) -> Result<Probe> {
        Ok(match self.ask_status()? {
            Ok(v) => Probe::Answers {
                paused: parse_paused_groups(&v),
            },
            Err(reason) => Probe::Silent(reason),
        })
    }

    pub fn status(&self) -> Result<Vec<Task>> {
        match self.ask_status()? {
            Ok(v) => Ok(parse_tasks(&v)),
            Err(reason) => Err(Error::daemon(&reason)),
        }
    }

    pub fn task(&self, id: u64) -> Result<Option<Task>> {
        Ok(self.status()?.into_iter().find(|t| t.id == id))
    }

    pub fn group_exists(&self, group: &str) -> Result<bool> {
        let v: Value = serde_json::from_str(&self.run(&["group", "--json"])?)
            .map_err(|e| Error::fail(format!("qrun: unreadable pueue groups: {e}")))?;
        Ok(v.get(group).is_some())
    }

    pub fn ensure_group(&self, group: &str, limit: u32) -> Result<()> {
        if !self.group_exists(group)? {
            self.run(&["group", "add", group])?;
            self.run(&["parallel", "-g", group, &limit.to_string()])?;
        }
        Ok(())
    }

    /// Let a paused group start its queued jobs again.
    pub fn resume(&self, group: &str) -> Result<()> {
        self.run(&["start", "-g", group]).map(|_| ())
    }

    /// Block until the task is done. Returns at once if it is gone.
    pub fn wait(&self, id: u64) -> Result<()> {
        let _ = self.exec(&["wait", &id.to_string(), "-q"])?;
        Ok(())
    }

    pub fn output(&self, id: u64) -> Result<String> {
        let raw = self.run(&["log", &id.to_string(), "--full", "--json"])?;
        let v: Value = serde_json::from_str(&raw)
            .map_err(|e| Error::fail(format!("qrun: unreadable pueue log: {e}")))?;
        parse_log_output(&v, id).ok_or_else(|| Error::fail(format!("qrun: no log for task {id}")))
    }

    pub fn remove(&self, id: u64) {
        let _ = self.exec(&["remove", &id.to_string()]);
    }
}

impl Default for Client {
    fn default() -> Self {
        Client::new()
    }
}

fn which(name: &str) -> Option<std::path::PathBuf> {
    std::env::var_os("PATH").and_then(|p| {
        std::env::split_paths(&p)
            .map(|d| d.join(name))
            .find(|f| f.is_file())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn sample() -> Value {
        json!({"tasks": {
            "3": {"id": 3, "created_at": "2026-12-18T21:00:00Z", "original_command": "sleep 5",
                  "command": "sleep 5", "path": "/tmp", "group": "heavy",
                  "status": {"Queued": {"enqueued_at": "2026-12-18T21:00:00Z"}}},
            "1": {"id": 1, "created_at": "2026-12-18T20:00:00Z", "original_command": "false",
                  "command": "false", "path": "/tmp", "group": "gpu",
                  "status": {"Done": {"enqueued_at": "2026-12-18T20:00:00Z",
                    "start": "2026-12-18T20:00:10Z", "end": "2026-12-18T20:00:12Z",
                    "result": {"Failed": 3}}}},
            "2": {"id": 2, "created_at": "2026-12-18T20:30:00Z", "original_command": "true",
                  "command": "true", "path": "/tmp", "group": "gpu",
                  "status": {"Done": {"enqueued_at": "2026-12-18T20:30:00Z",
                    "start": "2026-12-18T20:30:00Z", "end": "2026-12-18T20:30:01Z",
                    "result": "Success"}}}
        }})
    }

    #[test]
    fn parses_tasks_sorted() {
        let tasks = parse_tasks(&sample());
        assert_eq!(
            tasks.iter().map(|t| t.id).collect::<Vec<_>>(),
            vec![1, 2, 3]
        );
        assert_eq!(tasks[0].state, State::Done(Outcome::Failed(3)));
        assert_eq!(tasks[1].state, State::Done(Outcome::Success));
        assert_eq!(tasks[2].state, State::Queued);
        assert_eq!(tasks[0].group, "gpu");
        let secs = (tasks[0].end.unwrap() - tasks[0].start.unwrap()).num_seconds();
        assert_eq!(secs, 2);
    }

    #[test]
    fn finds_paused_groups() {
        let v = json!({"tasks": {}, "groups": {
            "default": {"status": "Running", "parallel_tasks": 1},
            "gpu": {"status": "Paused", "parallel_tasks": 1},
            "heavy": {"status": "Paused", "parallel_tasks": 2}}});
        assert_eq!(parse_paused_groups(&v), ["gpu", "heavy"]);
        assert!(parse_paused_groups(&json!({})).is_empty());
    }

    #[test]
    fn exit_codes() {
        assert_eq!(Outcome::Success.exit_code(), 0);
        assert_eq!(Outcome::Failed(3).exit_code(), 3);
        assert_eq!(Outcome::Failed(0).exit_code(), 1);
        assert_eq!(Outcome::Killed.exit_code(), 137);
        assert_eq!(Outcome::Other("Errored".into()).exit_code(), 1);
    }

    #[test]
    fn parses_log_output() {
        let v = json!({"5": {"task": {}, "output": "hi\n"}});
        assert_eq!(parse_log_output(&v, 5).as_deref(), Some("hi\n"));
        assert_eq!(parse_log_output(&v, 6), None);
    }
}
