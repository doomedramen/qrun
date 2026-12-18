//! The agentq commands.
use crate::config::{self, Config};
use crate::fmt;
use crate::pueue::{Client, Error, Result, State, Task};
use crate::quote;
use chrono::{DateTime, Local, Utc};
use serde_json::{json, Value};
use std::fs;
use std::io::IsTerminal;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

const LOG_KEEP_DAYS: u64 = 7;

/// A finished task, read from pueue or from the metadata file left behind.
#[derive(Debug)]
pub struct Finished {
    pub id: u64,
    pub word: String,
    pub exit: i32,
    pub waited: f64,
    pub ran: f64,
    pub log: PathBuf,
}

fn secs_between(a: Option<DateTime<Utc>>, b: Option<DateTime<Utc>>) -> f64 {
    match (a, b) {
        (Some(a), Some(b)) => (b - a).num_milliseconds().max(0) as f64 / 1000.0,
        _ => 0.0,
    }
}

/// `YYYYMMDD-HHMMSS-ID`, from the task's creation time (pueue reuses ids, the time tells them apart).
fn stem(created_at: &str, id: u64) -> String {
    let stamp = DateTime::parse_from_rfc3339(created_at)
        .map(|d| d.with_timezone(&Local).format("%Y%m%d-%H%M%S").to_string())
        .unwrap_or_else(|_| "00000000-000000".into());
    format!("{stamp}-{id}")
}

fn write_file(path: &Path, text: &str) -> Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)
            .map_err(|e| Error::fail(format!("agentq: cannot create {}: {e}", dir.display())))?;
    }
    fs::write(path, text)
        .map_err(|e| Error::fail(format!("agentq: cannot write {}: {e}", path.display())))
}

/// Delete logs and metadata older than a week.
pub fn prune_logs() {
    let Ok(entries) = fs::read_dir(config::log_dir()) else {
        return;
    };
    let cutoff = SystemTime::now() - Duration::from_secs(LOG_KEEP_DAYS * 86400);
    for e in entries.flatten() {
        if let Ok(m) = e.metadata().and_then(|m| m.modified()) {
            if m < cutoff {
                let _ = fs::remove_file(e.path());
            }
        }
    }
}

/// Save the log and metadata of a done task, then remove it from pueue.
fn finalize(client: &Client, t: &Task) -> Result<Finished> {
    let State::Done(outcome) = &t.state else {
        return Err(Error::fail(format!("agentq: task {} is not done", t.id)));
    };
    let base = config::log_dir().join(stem(&t.created_at, t.id));
    let log = base.with_extension("log");
    write_file(&log, &client.output(t.id)?)?;
    let fin = Finished {
        id: t.id,
        word: outcome.word().to_string(),
        exit: outcome.exit_code(),
        waited: secs_between(t.enqueued, t.start),
        ran: secs_between(t.start, t.end),
        log,
    };
    let meta = json!({
        "id": fin.id, "group": t.group, "command": t.command, "dir": t.path,
        "created_at": t.created_at, "result": fin.word, "exit": fin.exit,
        "waited_s": fin.waited, "ran_s": fin.ran, "log": fin.log,
    });
    write_file(&base.with_extension("json"), &meta.to_string())?;
    client.remove(t.id);
    prune_logs();
    Ok(fin)
}

fn read_meta(path: &Path) -> Option<Finished> {
    let v: Value = serde_json::from_str(&fs::read_to_string(path).ok()?).ok()?;
    Some(Finished {
        id: v.get("id")?.as_u64()?,
        word: v.get("result")?.as_str()?.to_string(),
        exit: v.get("exit")?.as_i64()? as i32,
        waited: v.get("waited_s")?.as_f64()?,
        ran: v.get("ran_s")?.as_f64()?,
        log: PathBuf::from(v.get("log")?.as_str()?),
    })
}

/// Newest saved log file of a task id (`*-ID.log`), if any.
fn newest_log_for(id: u64) -> Option<PathBuf> {
    let suffix = format!("-{id}.log");
    let mut names: Vec<PathBuf> = fs::read_dir(config::log_dir())
        .ok()?
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.ends_with(&suffix))
        })
        .collect();
    names.sort();
    names.pop()
}

fn saved_result(id: u64, created: Option<&str>) -> Result<Finished> {
    let path = match created {
        Some(c) => {
            Some(config::log_dir().join(stem(c, id)).with_extension("log")).filter(|p| p.exists())
        }
        None => newest_log_for(id),
    };
    path.and_then(|p| read_meta(&p.with_extension("json")))
        .ok_or_else(|| {
            Error::fail(format!(
                "agentq: task {id} is gone (cancelled or already removed?)"
            ))
        })
}

/// Block until the task is done and return its result.
fn wait_for(client: &Client, id: u64, created: Option<String>) -> Result<Finished> {
    let Some(t) = client.task(id)? else {
        return saved_result(id, created.as_deref());
    };
    let created = created.unwrap_or_else(|| t.created_at.clone());
    if t.created_at != created {
        return saved_result(id, Some(&created));
    }
    if !t.state.is_done() {
        client.wait(id)?;
    }
    match client.task(id)? {
        Some(t) if t.created_at == created && t.state.is_done() => finalize(client, &t),
        Some(t) if t.created_at == created => Err(Error::fail(format!(
            "agentq: task {id} is still {}",
            t.state.word()
        ))),
        _ => saved_result(id, Some(&created)),
    }
}

fn color() -> bool {
    std::io::stdout().is_terminal() && std::env::var_os("NO_COLOR").is_none()
}

/// Print header, tail of the log and the final line. Returns the exit code.
fn report(fin: &Finished, tail: usize) -> i32 {
    let text = fs::read(&fin.log)
        .map(|b| String::from_utf8_lossy(&b).into_owned())
        .unwrap_or_default();
    let (shown, total) = fmt::tail_lines(&text, tail);
    if total == 0 {
        println!("agentq: no output");
    } else if total > tail {
        println!(
            "agentq: last {tail} of {total} lines, full log {}",
            fin.log.display()
        );
    } else {
        println!("agentq: {total} line{}", if total == 1 { "" } else { "s" });
    }
    if !shown.is_empty() {
        println!("{shown}");
    }
    let line = format!(
        "agentq: task {} {} (exit {}), waited {}, ran {}, log {}",
        fin.id,
        fin.word,
        fin.exit,
        fmt::duration(fin.waited),
        fmt::duration(fin.ran),
        fin.log.display()
    );
    if color() {
        let c = if fin.exit == 0 { "32" } else { "31" };
        println!("\x1b[{c}m{line}\x1b[0m");
    } else {
        println!("{line}");
    }
    fin.exit
}

pub struct Queued {
    pub id: u64,
    pub created_at: String,
    pub attached: bool,
}

/// Queue a command, or attach to an identical one that is already queued or running.
pub fn queue(client: &Client, group: &str, dir: Option<&Path>, cmd: &[String]) -> Result<Queued> {
    let dir = match dir {
        Some(d) => d.to_path_buf(),
        None => std::env::current_dir()
            .map_err(|e| Error::fail(format!("agentq: no current directory: {e}")))?,
    };
    let dir = dir
        .canonicalize()
        .map_err(|e| Error::fail(format!("agentq: bad directory {}: {e}", dir.display())))?;
    let dir_s = dir.to_string_lossy().into_owned();
    let line = quote::join(cmd);
    let cfg = Config::load().map_err(Error::fail)?;

    client.status()?; // daemon check before anything else
    let lock_path = config::cache_dir().join("lock");
    write_file(&lock_path, "")?;
    let lock = fs::File::open(&lock_path).map_err(|e| Error::fail(format!("agentq: lock: {e}")))?;
    lock.lock()
        .map_err(|e| Error::fail(format!("agentq: lock: {e}")))?;

    client.ensure_group(group, cfg.limit(group))?;
    let tasks = client.status()?;
    if let Some(t) = tasks
        .iter()
        .find(|t| !t.state.is_done() && t.group == group && t.path == dir_s && t.command == line)
    {
        return Ok(Queued {
            id: t.id,
            created_at: t.created_at.clone(),
            attached: true,
        });
    }
    let out = client.run(&["add", "-g", group, "-w", &dir_s, "-p", "--", &line])?;
    let id: u64 = out.trim().parse().map_err(|_| {
        Error::fail(format!(
            "agentq: unexpected pueue add output: {}",
            out.trim()
        ))
    })?;
    let t = client
        .task(id)?
        .ok_or_else(|| Error::fail(format!("agentq: task {id} vanished after queueing")))?;
    Ok(Queued {
        id,
        created_at: t.created_at,
        attached: false,
    })
}

fn note_queued(q: &Queued, group: &str) {
    if q.attached {
        eprintln!(
            "agentq: identical command already queued or running, attached to task {}",
            q.id
        );
    } else {
        eprintln!("agentq: queued task {} in group {group}", q.id);
    }
}

pub fn run(group: &str, tail: usize, dir: Option<&Path>, cmd: &[String]) -> Result<i32> {
    let client = Client::new();
    let q = queue(&client, group, dir, cmd)?;
    note_queued(&q, group);
    let fin = wait_for(&client, q.id, Some(q.created_at))?;
    Ok(report(&fin, tail))
}

pub fn submit(group: &str, dir: Option<&Path>, cmd: &[String]) -> Result<i32> {
    let client = Client::new();
    let q = queue(&client, group, dir, cmd)?;
    if q.attached {
        eprintln!(
            "agentq: identical command already queued or running, attached to task {}",
            q.id
        );
    }
    println!("{}", q.id);
    Ok(0)
}

pub fn wait(id: u64, tail: usize) -> Result<i32> {
    let client = Client::new();
    client.status()?;
    let fin = wait_for(&client, id, None)?;
    Ok(report(&fin, tail))
}

fn home_short(p: &str) -> String {
    let home = config::home();
    match Path::new(p).strip_prefix(&home) {
        Ok(rest) if !home.as_os_str().is_empty() => format!("~/{}", rest.display())
            .trim_end_matches('/')
            .to_string(),
        _ => p.to_string(),
    }
}

pub fn status(json_out: bool) -> Result<i32> {
    let client = Client::new();
    let now = Utc::now();
    let tasks: Vec<Task> = client
        .status()?
        .into_iter()
        .filter(|t| !t.state.is_done())
        .collect();
    let rows: Vec<(String, String, &str, f64, f64, String, String)> = tasks
        .iter()
        .map(|t| {
            let (waited, ran) = match t.state {
                State::Running | State::Paused => (
                    secs_between(t.enqueued, t.start),
                    secs_between(t.start, Some(now)),
                ),
                _ => (secs_between(t.enqueued, Some(now)), 0.0),
            };
            (
                t.id.to_string(),
                t.group.clone(),
                t.state.word(),
                waited,
                ran,
                t.path.clone(),
                t.command.clone(),
            )
        })
        .collect();
    if json_out {
        let arr: Vec<Value> = rows
            .iter()
            .map(|r| {
                json!({"id": r.0.parse::<u64>().unwrap_or(0), "group": r.1, "state": r.2,
                "waited_s": r.3, "ran_s": r.4, "dir": r.5, "command": r.6})
            })
            .collect();
        println!("{}", Value::Array(arr));
        return Ok(0);
    }
    if rows.is_empty() {
        println!("agentq: queue empty");
        return Ok(0);
    }
    println!(
        "{:>4} {:<8} {:<8} {:>7} {:>7} {:<28} COMMAND",
        "ID", "GROUP", "STATE", "WAITED", "RAN", "DIR"
    );
    for r in &rows {
        let ran = if r.2 == "running" || r.2 == "paused" {
            fmt::duration(r.4)
        } else {
            "-".into()
        };
        println!(
            "{:>4} {:<8} {:<8} {:>7} {:>7} {:<28} {}",
            r.0,
            fmt::truncate(&r.1, 8),
            r.2,
            fmt::duration(r.3),
            ran,
            fmt::truncate(&home_short(&r.5), 28),
            fmt::truncate(&r.6, 60)
        );
    }
    Ok(0)
}

pub fn log(id: u64, print: bool) -> Result<i32> {
    let client = Client::new();
    let path = match client.task(id)? {
        Some(t) => {
            // A live (or not yet collected) task: snapshot what it has printed so far.
            let p = config::log_dir()
                .join(stem(&t.created_at, t.id))
                .with_extension("log");
            write_file(&p, &client.output(id)?)?;
            p
        }
        None => newest_log_for(id)
            .ok_or_else(|| Error::fail(format!("agentq: no log for task {id}")))?,
    };
    if print {
        let text = fs::read(&path)
            .map_err(|e| Error::fail(format!("agentq: cannot read {}: {e}", path.display())))?;
        print!("{}", String::from_utf8_lossy(&text));
    } else {
        println!("{}", path.display());
    }
    Ok(0)
}

pub fn cancel(id: u64) -> Result<i32> {
    let client = Client::new();
    let Some(t) = client.task(id)? else {
        return Err(Error::fail(format!("agentq: no task {id}")));
    };
    match t.state {
        State::Running | State::Paused => {
            client.run(&["kill", &id.to_string()])?;
            client.wait(id)?;
            if let Some(t) = client.task(id)? {
                if t.state.is_done() {
                    finalize(&client, &t)?;
                }
            }
        }
        State::Done(_) => {
            finalize(&client, &t)?;
        }
        State::Queued | State::Stashed => client.remove(id),
    }
    println!("agentq: cancelled task {id}");
    Ok(0)
}
