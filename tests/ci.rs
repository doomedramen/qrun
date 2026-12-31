//! Runs `scripts/ci` with a stand-in for `gh` ("A red run" in docs/architecture.md). Needs `jq`.
use std::path::PathBuf;
use std::process::{Command, Output};

use serde_json::{json, Value};

/// Answers from files, as the API of GitHub does, and writes down which run is started again.
const GH: &str = r#"#!/bin/sh
set -eu
cd "$STATE"
for last; do :; done
case "$*" in
    *"/actions/runs/7/jobs?per_page=100 --jq "*) jq -r "$last" jobs ;;
    *"/check-runs/1/annotations --jq "*) jq -r "$last" annotations ;;
    *"/actions/runs/7 --jq "*) jq -r "$last" run ;;
    *"/actions/workflows/5/runs -f event=push -f branch=main "*) jq -r "$last" newest ;;
    "run rerun 7 --failed") echo again >>started ;;
    *) echo "gh stand-in: $*" >&2; exit 9 ;;
esac
"#;

const NO_MACHINE: &str =
    "The job was not acquired by Runner of type hosted even after multiple attempts";

struct Github {
    dir: PathBuf,
}

impl Github {
    /// Run 7, a first try and the newest of its workflow, in which one job passed. Job 1 is `mac`.
    fn new(name: &str, mac: &Value, said: &str) -> Github {
        let dir = std::env::temp_dir().join(format!("qrun-ci-{name}-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("bin")).unwrap();
        let github = Github { dir };
        // `gh` is written by a shell for the reason in tests/q.rs.
        let script = r#"printf %s "$1" >bin/gh && chmod +x bin/gh"#;
        let mut c = Command::new("sh");
        c.args(["-euc", script, "sh", GH]).current_dir(&github.dir);
        assert!(c.status().unwrap().success());
        let linux = json!({"id": 2, "name": "Linux", "conclusion": "success", "steps": [{"name": "Test", "conclusion": "success"}]});
        github.write("jobs", &json!({"jobs": [linux, mac]}));
        github.write(
            "annotations",
            &json!([{"message": said}, {"message": "Due to capacity constraints"}]),
        );
        github.run(1);
        github.newest(7);
        github
    }

    fn write(&self, file: &str, value: &Value) {
        std::fs::write(self.dir.join(file), value.to_string()).unwrap();
    }

    fn run(&self, attempt: u32) {
        let run = json!({"run_attempt": attempt, "workflow_id": 5, "event": "push", "head_branch": "main"});
        self.write("run", &run);
    }

    fn newest(&self, id: u32) {
        self.write("newest", &json!({"workflow_runs": [{"id": id}]}));
    }

    fn ci(&self, command: &str) -> Output {
        let path = std::env::var("PATH").unwrap();
        Command::new("sh")
            .args([
                concat!(env!("CARGO_MANIFEST_DIR"), "/scripts/ci"),
                command,
                "7",
            ])
            .env("PATH", format!("{}/bin:{path}", self.dir.display()))
            .env("STATE", &self.dir)
            .output()
            .unwrap()
    }

    fn started(&self) -> usize {
        std::fs::read_to_string(self.dir.join("started")).map_or(0, |s| s.lines().count())
    }
}

impl Drop for Github {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn job(conclusion: Option<&str>, steps: &Value) -> Value {
    json!({"id": 1, "name": "macOS", "conclusion": conclusion, "steps": steps})
}

#[test]
fn only_a_missing_machine_is_repeated() {
    let failed = json!([{"name": "Build", "conclusion": "success"}, {"name": "Test", "conclusion": "failure"}]);
    let cases = [
        (
            "missing",
            job(Some("cancelled"), &json!([])),
            NO_MACHINE,
            3,
            "no machine  macOS\n",
        ),
        (
            "stopped",
            job(Some("cancelled"), &json!([])),
            "Canceling since a higher priority request exists",
            1,
            "stopped     macOS\n",
        ),
        (
            "failed",
            job(Some("failure"), &failed),
            "Process completed with exit code 101.",
            1,
            "failed      macOS (Test)\n",
        ),
        (
            "unfinished",
            job(None, &json!([])),
            "",
            4,
            "unfinished  macOS\n",
        ),
        (
            "passed",
            job(Some("success"), &json!([])),
            "",
            0,
            "passed      macOS\n",
        ),
    ];
    for (name, mac, said, code, line) in cases {
        let github = Github::new(name, &mac, said);
        let o = github.ci("look");
        assert_eq!(o.status.code(), Some(code), "{name}: {o:?}");
        let printed = String::from_utf8(o.stdout).unwrap();
        assert_eq!(printed, format!("passed      Linux\n{line}"), "{name}");
        assert_eq!(github.started(), 0, "{name}");

        let o = github.ci("repeat");
        assert_eq!(o.status.code(), Some(0), "{name}: {o:?}");
        assert_eq!(
            github.started(),
            usize::from(name == "missing"),
            "{name}: {o:?}"
        );
    }
}

#[test]
fn a_failed_check_beside_a_missing_machine_is_not_repeated() {
    let github = Github::new("both", &job(Some("cancelled"), &json!([])), NO_MACHINE);
    let linux = json!({"id": 2, "name": "Linux", "conclusion": "failure", "steps": []});
    github.write(
        "jobs",
        &json!({"jobs": [job(Some("cancelled"), &json!([])), linux]}),
    );
    assert_eq!(github.ci("look").status.code(), Some(1));
    let o = github.ci("repeat");
    assert_eq!((o.status.code(), github.started()), (Some(0), 0), "{o:?}");
}

#[test]
fn an_older_run_is_not_repeated_and_the_eighth_try_is_the_last() {
    let github = Github::new("limits", &job(Some("cancelled"), &json!([])), NO_MACHINE);
    github.newest(8);
    let o = github.ci("repeat");
    assert_eq!((o.status.code(), github.started()), (Some(0), 0), "{o:?}");

    github.newest(7);
    github.run(8);
    let o = github.ci("repeat");
    assert_eq!((o.status.code(), github.started()), (Some(3), 0), "{o:?}");

    github.run(7);
    let o = github.ci("repeat");
    assert_eq!((o.status.code(), github.started()), (Some(0), 1), "{o:?}");
}

/// GitHub finds the workflows by their names, and says nothing if there is none of that name.
#[test]
fn the_workflows_that_are_repeated_have_the_names_that_are_asked_for() {
    let read = |file: &str| {
        std::fs::read_to_string(format!(
            "{}/.github/workflows/{file}",
            env!("CARGO_MANIFEST_DIR")
        ))
        .unwrap()
    };
    assert!(read("repeat.yml").contains("\n    workflows: [CI, Release, Try a release]\n"));
    assert!(read("ci.yml").contains("\nname: CI\n"));
    assert!(read("release.yml").contains("\nname: Release\n"));
    assert!(read("try-release.yml").contains("\nname: Try a release\n"));
}
