//! Runs `scripts/release draft` and `check-draft` with a stand-in for `gh`, on archives that are none. The other steps are run by the
//! release workflow itself ("The release workflow" in docs/architecture.md). Needs `git`, `jq` and `shasum`.
use std::path::PathBuf;
use std::process::{Command, Output};

use serde_json::{json, Value};

/// Keeps the releases in a file, as the API of GitHub lists them, and writes down what would change them.
/// With `UPLOAD=fails` a draft gets only its first file. What a draft has is downloaded from `dist`. A run for the tag goes
/// on if there is a file `run`.
const GH: &str = r#"#!/bin/sh
set -eu
cd "$STATE"
case "$*" in
    "api repos/o/r/commits/tags/v1.2.3 --jq .sha") cat tag ;;
    "api --paginate repos/o/r/releases --jq "*) jq -r "$5" releases ;;
    "api repos/o/r/actions/workflows/release.yml/runs?event=push&branch=v1.2.3 --jq "*)
        if [ -e run ]; then status=queued; else status=completed; fi
        echo "{\"workflow_runs\": [{\"id\": 7, \"status\": \"$status\"}]}" | jq -r "$4"
        ;;
    "release download v1.2.3 --dir "*) cp -R dist "$5" ;;
    "api --method DELETE repos/o/r/releases/"*)
        echo delete >>changes
        jq "map(select(.id != ${4##*/}))" releases >new
        mv new releases
        ;;
    "release create v1.2.3 "*" --draft --verify-tag "*)
        echo create >>changes
        shift 3
        assets=
        for notes in "$@"; do :; done
        cp "$notes" notes
        while [ "$1" != --draft ]; do
            sum=$(shasum -a 256 "$DIST/$1")
            assets="$assets{\"name\": \"$1\", \"digest\": \"sha256:${sum%% *}\"},"
            shift
            [ "$UPLOAD" = works ] || break
        done
        jq ". + [{id: 99, tag_name: \"v1.2.3\", draft: true, assets: [${assets%,}]}]" releases >new
        mv new releases
        [ "$UPLOAD" = works ]
        ;;
    *) echo "gh stand-in: $*" >&2; exit 9 ;;
esac
"#;

struct Checkout {
    dir: PathBuf,
}

impl Checkout {
    /// A checkout of version 1.2.3 with the script, the four archives in `dist`, and a tag on GitHub that is at its commit.
    fn new(name: &str, releases: &Value) -> Checkout {
        let dir = std::env::temp_dir().join(format!("qrun-release-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let checkout = Checkout { dir };
        std::fs::write(checkout.dir.join("releases"), releases.to_string()).unwrap();
        // `gh` is written by a shell for the reason in tests/q.rs.
        checkout.sh(
            r#"mkdir bin dist scripts
            printf %s "$1" >bin/gh && chmod +x bin/gh
            cp "$2/release" "$2/install.sh" "$2/release-notes.md" scripts
            printf '[package]\nversion = "1.2.3"\n' >Cargo.toml
            git init -q . && git add Cargo.toml
            git -c user.name=t -c user.email=t@example.com -c commit.gpgsign=false commit -qm first
            git rev-parse HEAD >tag
            cd dist
            for system in apple-darwin unknown-linux-musl; do
                for target in "aarch64-$system" "x86_64-$system"; do
                    echo "$target" >"qrun-1.2.3-$target.tar.gz"
                    shasum -a 256 "qrun-1.2.3-$target.tar.gz" >"qrun-1.2.3-$target.tar.gz.sha256"
                done
            done
            cd ..
            scripts/release installer dist"#,
            &[GH, concat!(env!("CARGO_MANIFEST_DIR"), "/scripts")],
        );
        checkout
    }

    fn sh(&self, script: &str, args: &[&str]) {
        let mut c = Command::new("sh");
        c.args(["-euc", script, "sh"]).args(args);
        let o = c.current_dir(&self.dir).output().unwrap();
        assert!(o.status.success(), "{script}: {o:?}");
    }

    fn draft(&self, tag: &str, upload: &str) -> Output {
        self.release(&["draft", tag, "dist"], upload)
    }

    fn release(&self, args: &[&str], upload: &str) -> Output {
        let path = std::env::var("PATH").unwrap();
        Command::new("sh")
            .arg("scripts/release")
            .args(args)
            .env("PATH", format!("{}/bin:{path}", self.dir.display()))
            .env("STATE", &self.dir)
            .env("DIST", self.dir.join("dist"))
            .env("UPLOAD", upload)
            .env("GH_REPO", "o/r")
            .current_dir(&self.dir)
            .output()
            .unwrap()
    }

    fn releases(&self) -> Value {
        serde_json::from_slice(&std::fs::read(self.dir.join("releases")).unwrap()).unwrap()
    }
}

impl Drop for Checkout {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

#[test]
fn a_second_run_leaves_one_complete_draft() {
    let others = json!([
        {"id": 1, "tag_name": "v1.2.2", "draft": false, "assets": []},
        {"id": 2, "tag_name": "v1.2.4", "draft": true, "assets": []},
    ]);
    // What a run that was stopped while it uploaded leaves, twice.
    let mut before = others.clone();
    for id in [3, 4] {
        let half = json!({"id": id, "tag_name": "v1.2.3", "draft": true, "assets": []});
        before.as_array_mut().unwrap().push(half);
    }
    let c = Checkout::new("again", &before);

    let o = c.draft("v1.2.3", "fails");
    assert_eq!(o.status.code(), Some(1), "{o:?}");
    assert_eq!(c.releases(), others, "{o:?}");

    for _ in 0..2 {
        let o = c.draft("v1.2.3", "works");
        assert!(o.status.success(), "{o:?}");
        let after = c.releases();
        let after = after.as_array().unwrap();
        assert_eq!(after[..2], others.as_array().unwrap()[..], "{o:?}");
        assert_eq!(after.len(), 3, "{after:?}");
        assert_eq!(after[2]["draft"], true);
        let names = after[2]["assets"].as_array().unwrap().iter();
        let names: Vec<&str> = names.map(|a| a["name"].as_str().unwrap()).collect();
        assert_eq!(names.len(), 9, "{names:?}");
        assert!(names.contains(&"install.sh"));
        assert!(names.contains(&"qrun-1.2.3-x86_64-unknown-linux-musl.tar.gz"));
        assert!(names.contains(&"qrun-1.2.3-aarch64-apple-darwin.tar.gz.sha256"));
        let notes = std::fs::read_to_string(c.dir.join("notes")).unwrap();
        assert!(notes.contains("/releases/download/v1.2.3/install.sh | sh\n"));
        assert!(notes.contains("cargo install --locked qrun@1.2.3\n"));
        assert!(!notes.contains("VERSION"), "{notes}");
    }
}

#[test]
fn a_draft_is_published_only_if_it_is_whole_and_alone() {
    let release =
        |id: u32, draft: bool| json!({"id": id, "tag_name": "v1.2.3", "draft": draft, "assets": []});
    let one = json!([release(1, true)]);
    for (name, releases, tag, broken, message) in [
        ("whole", &one, "v1.2.3", "", ""),
        ("no-draft", &json!([]), "v1.2.3", "", "there is no draft"),
        (
            "two-drafts",
            &json!([release(1, true), release(2, true)]),
            "v1.2.3",
            "",
            "more than one draft",
        ),
        (
            "out",
            &json!([release(1, false)]),
            "v1.2.3",
            "",
            "published already",
        ),
        ("run", &one, "v1.2.3", "touch run", "run 7 for v1.2.3"),
        (
            "other-tag",
            &one,
            "v1.2.4",
            "",
            "the version in Cargo.toml is 1.2.3",
        ),
        (
            "bad-archive",
            &one,
            "v1.2.3",
            "echo x >>dist/qrun-1.2.3-x86_64-apple-darwin.tar.gz",
            "FAILED",
        ),
        (
            "no-archive",
            &one,
            "v1.2.3",
            "rm dist/*x86_64-apple-darwin.tar.gz",
            "x86_64-apple-darwin",
        ),
        (
            "bad-installer",
            &one,
            "v1.2.3",
            "echo >>dist/install.sh",
            "install.sh is not the one",
        ),
        (
            "more",
            &one,
            "v1.2.3",
            "touch dist/more",
            "10 files, and should have 9",
        ),
    ] {
        let c = Checkout::new(name, releases);
        c.sh(broken, &[]);
        let o = c.release(&["check-draft", tag], "works");
        let said = String::from_utf8_lossy(&[&o.stdout[..], &o.stderr[..]].concat()).into_owned();
        assert_eq!(o.status.success(), message.is_empty(), "{name}: {said}");
        let message = if message.is_empty() {
            "has all 9 files"
        } else {
            message
        };
        assert!(said.contains(message), "{name}: {said}");
        assert!(!c.dir.join("changes").exists(), "{name}: {said}");
    }
}

#[test]
fn a_draft_that_cannot_be_right_changes_nothing() {
    let draft = json!({"id": 1, "tag_name": "v1.2.3", "draft": true, "assets": []});
    let published = json!({"id": 2, "tag_name": "v1.2.3", "draft": false, "assets": []});
    let one = json!([draft]);
    for (name, releases, tag, broken, message) in [
        (
            "published",
            &json!([draft, published]),
            "v1.2.3",
            "",
            "published already",
        ),
        (
            "version",
            &one,
            "v1.2.4",
            "",
            "the version in Cargo.toml is 1.2.3",
        ),
        ("moved", &one, "v1.2.3", "echo 0123 >tag", "is at 0123 now"),
        (
            "damaged",
            &one,
            "v1.2.3",
            "echo x >>dist/qrun-1.2.3-x86_64-apple-darwin.tar.gz",
            "FAILED",
        ),
        (
            "installer",
            &one,
            "v1.2.3",
            "sed 's/ sum=../ sum=00/' dist/install.sh >x; mv x dist/install.sh",
            "install.sh is not the one for these archives",
        ),
        (
            "missing",
            &one,
            "v1.2.3",
            "rm dist/*x86_64-apple-darwin*",
            "x86_64-apple-darwin",
        ),
    ] {
        let c = Checkout::new(name, releases);
        c.sh(broken, &[]);
        let o = c.draft(tag, "works");
        let said = [&o.stdout[..], &o.stderr[..]].concat();
        let said = String::from_utf8_lossy(&said);
        assert!(
            !o.status.success() && said.contains(message),
            "{name}: {o:?}"
        );
        assert!(!c.dir.join("changes").exists(), "{name}: {o:?}");
        assert_eq!(c.releases(), *releases, "{name}");
    }
}
