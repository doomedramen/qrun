//! Runs against the real pueue daemon, in a private group. Skipped (with a note) if the daemon is down.
use std::path::PathBuf;
use std::process::{Command, Output};

struct Env {
    group: String,
    home: PathBuf,
}

impl Env {
    fn new(name: &str) -> Option<Env> {
        let up = Command::new("pueue")
            .args(["status", "--json"])
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false);
        if !up {
            eprintln!("qrun integration test {name}: pueue daemon is down, skipped");
            return None;
        }
        let group = format!("qrun-test-{name}-{}", std::process::id());
        let home = std::env::temp_dir().join(&group);
        std::fs::create_dir_all(&home).unwrap();
        std::fs::write(home.join("config.toml"), format!("[groups]\n{group} = 1\n")).unwrap();
        Some(Env { group, home })
    }

    fn qrun(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_qrun"))
            .args(args)
            .env("QRUN_HOME", &self.home)
            .env("QRUN_CONFIG", self.home.join("config.toml"))
            .env("NO_COLOR", "1")
            .output()
            .unwrap()
    }

    /// `qrun run -g GROUP [extra] -- cmd`
    fn run(&self, extra: &[&str], cmd: &[&str]) -> Output {
        let mut a = vec!["run", "-g", &self.group];
        a.extend_from_slice(extra);
        a.push("--");
        a.extend_from_slice(cmd);
        self.qrun(&a)
    }
}

impl Drop for Env {
    fn drop(&mut self) {
        let _ = Command::new("pueue")
            .args(["clean", "-g", &self.group])
            .output();
        let _ = Command::new("pueue")
            .args(["remove", "-g", &self.group])
            .output();
        let _ = Command::new("pueue")
            .args(["group", "remove", &self.group])
            .output();
        let _ = std::fs::remove_dir_all(&self.home);
    }
}

fn out(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).into_owned()
}

#[test]
fn run_reports_exit_codes() {
    let Some(e) = Env::new("exit") else { return };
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

#[test]
fn arguments_survive_quoting() {
    let Some(e) = Env::new("quote") else { return };
    let tricky = "a b 'q' \"d\" $HOME; echo x";
    let o = e.run(&[], &["sh", "-c", "printf '[%s]' \"$0\"", tricky]);
    assert_eq!(o.status.code(), Some(0), "{}", out(&o));
    assert!(out(&o).contains(&format!("[{tricky}]")), "{}", out(&o));
}

#[test]
fn tail_limits_output_and_keeps_full_log() {
    let Some(e) = Env::new("tail") else { return };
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
fn submit_then_wait_and_dedupe() {
    let Some(e) = Env::new("submit") else { return };
    let a = e.qrun(&[
        "submit",
        "-g",
        &e.group,
        "--",
        "sh",
        "-c",
        "sleep 2; echo done-it; exit 4",
    ]);
    assert_eq!(a.status.code(), Some(0));
    let id1 = out(&a).trim().to_string();
    assert!(id1.parse::<u64>().is_ok(), "{id1}");

    let b = e.qrun(&[
        "submit",
        "-g",
        &e.group,
        "--",
        "sh",
        "-c",
        "sleep 2; echo done-it; exit 4",
    ]);
    assert_eq!(
        out(&b).trim(),
        id1,
        "identical command must attach to the same task"
    );
    assert!(
        String::from_utf8_lossy(&b.stderr).contains("attached"),
        "{:?}",
        b.stderr
    );

    let w = e.qrun(&["wait", &id1]);
    assert_eq!(w.status.code(), Some(4), "{}", out(&w));
    assert!(out(&w).contains("done-it"), "{}", out(&w));
    assert!(out(&w).contains("failed (exit 4)"), "{}", out(&w));

    // Finished tasks are cleaned out of pueue, and a second wait still answers from the saved result.
    let st = e.qrun(&["status", "--json"]);
    assert!(!out(&st).contains(&e.group), "{}", out(&st));
    let w2 = e.qrun(&["wait", &id1]);
    assert_eq!(w2.status.code(), Some(4), "{}", out(&w2));
}

#[test]
fn caller_environment_reaches_the_job() {
    let Some(e) = Env::new("env") else { return };
    let o = Command::new(env!("CARGO_BIN_EXE_qrun"))
        .args([
            "run",
            "-g",
            &e.group,
            "--",
            "sh",
            "-c",
            "echo target=$QRUN_TEST_VAR",
        ])
        .env("QRUN_HOME", &e.home)
        .env("QRUN_CONFIG", e.home.join("config.toml"))
        .env("QRUN_TEST_VAR", "/some/where")
        .output()
        .unwrap();
    assert!(out(&o).contains("target=/some/where"), "{}", out(&o));
}

/// Queue with the given config text. A bad config fails before the daemon is contacted, so this
/// needs no daemon and queues nothing.
fn run_with_config(name: &str, config: impl AsRef<[u8]>) -> Output {
    let home = std::env::temp_dir().join(format!("qrun-test-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&home).unwrap();
    std::fs::write(home.join("config.toml"), config).unwrap();
    let o = Command::new(env!("CARGO_BIN_EXE_qrun"))
        .args(["run", "--", "true"])
        .env("QRUN_HOME", &home)
        .env("QRUN_CONFIG", home.join("config.toml"))
        .env("QRUN_PUEUE", home.join("no-pueue")) // contacting the daemon would change the error
        .output()
        .unwrap();
    let _ = std::fs::remove_dir_all(&home);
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
    let Some(e) = Env::new("no-config") else {
        return;
    };
    std::fs::remove_file(e.home.join("config.toml")).unwrap();
    let o = e.run(&[], &["true"]);
    let err = String::from_utf8_lossy(&o.stderr);
    assert_eq!(o.status.code(), Some(0), "{err}");
    assert!(!err.contains("bad config"), "{err}");
}
