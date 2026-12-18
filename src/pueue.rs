//! Thin wrapper over the `pueue` CLI and its `--json` output.
use chrono::{DateTime, Utc};
use serde_json::Value;
use std::process::{Command, Output};

/// An agentq failure with the process exit code to use.
#[derive(Debug)]
pub struct Error {
    pub code: i32,
    pub msg: String,
}

impl Error {
    pub fn daemon(msg: impl Into<String>) -> Error {
        Error {
            code: 2,
            msg: msg.into(),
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

pub struct Client {
    bin: String,
}

const DAEMON_HINT: &str = "agentq: pueue daemon is not running; fix: brew services start pueue";

impl Client {
    pub fn new() -> Client {
        let bin = std::env::var("AGENTQ_PUEUE").unwrap_or_else(|_| {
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
        Client { bin }
    }

    fn exec(&self, args: &[&str]) -> Result<Output> {
        Command::new(&self.bin).args(args).output().map_err(|e| {
            if e.kind() == std::io::ErrorKind::NotFound {
                Error::daemon("agentq: pueue is not installed; fix: brew install pueue")
            } else {
                Error::fail(format!("agentq: cannot run pueue: {e}"))
            }
        })
    }

    /// Run a pueue command and return stdout, failing with pueue's message.
    pub fn run(&self, args: &[&str]) -> Result<String> {
        let out = self.exec(args)?;
        if out.status.success() {
            Ok(String::from_utf8_lossy(&out.stdout).into_owned())
        } else {
            let err = String::from_utf8_lossy(&out.stderr);
            let err = if err.trim().is_empty() {
                String::from_utf8_lossy(&out.stdout).into_owned()
            } else {
                err.into_owned()
            };
            Err(Error::fail(format!(
                "agentq: pueue {}: {}",
                args.join(" "),
                err.trim()
            )))
        }
    }

    /// `pueue status --json`, which doubles as the daemon check.
    pub fn status(&self) -> Result<Vec<Task>> {
        let out = self.exec(&["status", "--json"])?;
        if !out.status.success() {
            return Err(Error::daemon(DAEMON_HINT));
        }
        let v: Value = serde_json::from_slice(&out.stdout)
            .map_err(|e| Error::fail(format!("agentq: unreadable pueue status: {e}")))?;
        Ok(parse_tasks(&v))
    }

    pub fn task(&self, id: u64) -> Result<Option<Task>> {
        Ok(self.status()?.into_iter().find(|t| t.id == id))
    }

    pub fn group_exists(&self, group: &str) -> Result<bool> {
        let v: Value = serde_json::from_str(&self.run(&["group", "--json"])?)
            .map_err(|e| Error::fail(format!("agentq: unreadable pueue groups: {e}")))?;
        Ok(v.get(group).is_some())
    }

    pub fn ensure_group(&self, group: &str, limit: u32) -> Result<()> {
        if !self.group_exists(group)? {
            self.run(&["group", "add", group])?;
            self.run(&["parallel", "-g", group, &limit.to_string()])?;
        }
        Ok(())
    }

    /// Block until the task is done. Returns at once if it is gone.
    pub fn wait(&self, id: u64) -> Result<()> {
        let _ = self.exec(&["wait", &id.to_string(), "-q"])?;
        Ok(())
    }

    pub fn output(&self, id: u64) -> Result<String> {
        let raw = self.run(&["log", &id.to_string(), "--full", "--json"])?;
        let v: Value = serde_json::from_str(&raw)
            .map_err(|e| Error::fail(format!("agentq: unreadable pueue log: {e}")))?;
        parse_log_output(&v, id).ok_or_else(|| Error::fail(format!("agentq: no log for task {id}")))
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
