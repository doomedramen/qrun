//! Runs `scripts/q` in a git repository of its own, with stand-ins for `qrun`, and for an `agentq`
//! that it must never call.
use std::path::PathBuf;
use std::process::{Command, Output};

/// Prints its name and arguments and exits with 3.
const QRUN: &str = r#"[ "$1" = --version ] && { echo version; exit 0; }
printf '%s' "$NAME"; printf ' [%s]' "$@"; echo; echo "$NAME err" >&2; exit 3"#;

struct Repo {
    dir: PathBuf,
}

impl Repo {
    /// A main checkout in `main`, a worktree of it in `tree` that holds the script, and a `bin`
    /// for the `PATH` with nothing but an `agentq` that leaves a file `called` when it is started.
    fn new(name: &str) -> Repo {
        let dir = std::env::temp_dir().join(format!("qrun-q-{name}-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("bin")).unwrap();
        // The script prints real paths, and the temporary directory of macOS is behind a link.
        let repo = Repo {
            dir: dir.canonicalize().unwrap(),
        };
        repo.git(&["init", "-q", "main"]);
        let commit = "-C main -c user.name=t -c user.email=t@example.com commit -q --allow-empty";
        let mut args: Vec<&str> = commit.split(' ').collect();
        args.extend(["-m", "first"]);
        repo.git(&args);
        repo.git(&["-C", "main", "worktree", "add", "-q", "../tree"]);
        for checkout in ["main", "tree"] {
            std::fs::create_dir_all(repo.dir.join(checkout).join("scripts")).unwrap();
            let script = concat!(env!("CARGO_MANIFEST_DIR"), "/scripts/q");
            let copy = repo.path(&format!("{checkout}/scripts/q"));
            repo.sh("cp \"$1\" \"$2\"", &[script, &copy]);
        }
        let body = format!("echo \"$@\" >>'{}'; exit 4", repo.path("called"));
        repo.stand_in("bin/agentq", "agentq", &body);
        repo
    }

    /// A command that sees nothing of this machine's own `qrun`, `agentq` or git settings.
    fn command(&self, program: &str) -> Command {
        let mut c = Command::new(program);
        c.env_clear()
            .env("PATH", format!("{}:/usr/bin:/bin", self.path("bin")))
            .env("HOME", &self.dir)
            .current_dir(&self.dir);
        c
    }

    fn git(&self, args: &[&str]) {
        let o = self.command("git").args(args).output().unwrap();
        assert!(o.status.success(), "git {args:?}: {o:?}");
    }

    /// Every file that a test starts is written by a shell. If this process wrote it, a child that
    /// another test starts at that moment would hold it open for writing until its own `exec`, and
    /// Linux does not run such a file ("Text file busy").
    fn sh(&self, script: &str, args: &[&str]) {
        let mut c = self.command("sh");
        let o = c.args(["-c", script, "sh"]).args(args).output().unwrap();
        assert!(o.status.success(), "{script}: {o:?}");
    }

    fn path(&self, name: &str) -> String {
        self.dir.join(name).to_string_lossy().into_owned()
    }

    fn stand_in(&self, path: &str, name: &str, body: &str) {
        let file = self.dir.join(path);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        let text = format!("#!/bin/sh\nNAME={name}\n{body}\n");
        let script = "printf %s \"$2\" >\"$1\" && chmod 755 \"$1\"";
        self.sh(script, &[&self.path(path), &text]);
    }

    fn built(&self) {
        self.stand_in("main/target/release/qrun", "built", QRUN);
    }

    fn installed(&self) {
        self.stand_in("bin/qrun", "installed", QRUN);
    }

    /// `scripts/q run -g heavy -- echo 'a  b'` in the worktree.
    fn q(&self) -> Command {
        let mut c = self.command("scripts/q");
        c.args(["run", "-g", "heavy", "--", "echo", "a  b"])
            .current_dir(self.dir.join("tree"));
        c
    }
}

impl Drop for Repo {
    fn drop(&mut self) {
        let called = self.dir.join("called").exists();
        let _ = std::fs::remove_dir_all(&self.dir);
        if !std::thread::panicking() {
            assert!(!called, "scripts/q started agentq");
        }
    }
}

const ARGS: &str = "[run] [-g] [heavy] [--] [echo] [a  b]";

/// Exactly this output and exit code, so nothing from the script itself.
#[track_caller]
fn check(o: Output, stdout: &str, stderr: &str, code: i32) {
    assert_eq!(String::from_utf8_lossy(&o.stdout), stdout);
    assert_eq!(String::from_utf8_lossy(&o.stderr), stderr);
    assert_eq!(o.status.code(), Some(code));
}

#[test]
fn the_built_qrun_comes_before_the_installed_one() {
    let r = Repo::new("built");
    r.built();
    r.installed();
    // The build of a worktree is not the one to use.
    r.stand_in("tree/target/release/qrun", "worktree", QRUN);
    let built = format!("built {ARGS}\n");
    check(r.q().output().unwrap(), &built, "built err\n", 3);

    let mut in_main = r.q();
    in_main.current_dir(r.dir.join("main"));
    check(in_main.output().unwrap(), &built, "built err\n", 3);
}

#[test]
fn an_unusable_built_qrun_is_passed_over() {
    let r = Repo::new("unusable");
    r.installed();
    let installed = format!("installed {ARGS}\n");
    check(r.q().output().unwrap(), &installed, "installed err\n", 3);

    for end in ["exit 1", "kill -9 $$"] {
        let body = format!("echo broken; echo broken >&2; {end}");
        r.stand_in("main/target/release/qrun", "broken", &body);
        check(r.q().output().unwrap(), &installed, "installed err\n", 3);
    }

    r.built();
    let mut off = r.q();
    off.env("QRUN_DOGFOOD", "0");
    check(off.output().unwrap(), &installed, "installed err\n", 3);

    // Without a repository there is no main checkout to look in.
    std::fs::remove_file(r.dir.join("tree/.git")).unwrap();
    check(r.q().output().unwrap(), &installed, "installed err\n", 3);
}

#[test]
fn with_no_qrun_at_all_it_says_so() {
    let r = Repo::new("none");
    let line = "scripts/q: no usable qrun built from main, and no qrun on PATH\n";
    check(r.q().output().unwrap(), "", line, 125);

    r.built();
    let mut off = r.q();
    off.env("QRUN_DOGFOOD", "0");
    check(off.output().unwrap(), "", line, 125);
}

#[test]
fn only_run_is_accepted() {
    let r = Repo::new("usage");
    r.built();
    let mut status = r.command("scripts/q");
    status.arg("status").current_dir(r.dir.join("tree"));
    let line = "scripts/q: usage: scripts/q run ARGS...\n";
    check(status.output().unwrap(), "", line, 125);
}
