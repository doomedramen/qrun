//! `launchctl bootout` without the label of a service ends the login session of the user. This runs the clean-up of the
//! scripts that call it, and looks for calls without a check. Needs `perl` and `shasum`.
//!
//! The real `launchctl` is out of reach here, whatever a script does: a stand-in is first on the `PATH`, which is
//! looked at right before each script starts, macOS refuses to run the real one, and the user is one that is not there.
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const FULL: &str = "dev.qrun.daemon.672002c9c8d07c25";

/// Writes the stand-ins into `bin`, and an archive as `scripts/release try` takes it. `date` gives 3 seconds more each
/// time and `getconf` says that there is no core, so that the benchmark of the demo takes no time. The process id that
/// `qrun` leaves would be the whole process group of the script.
const SET_UP: &str = r#"
mkdir bin
stand_in() { { echo '#!/bin/sh'; cat; } >"$1" && chmod +x "$1"; }
stand_in bin/launchctl <<'END'
echo "$*" >>"$TOP/calls"
END
stand_in bin/id <<'END'
echo "$USER_ID"
END
stand_in bin/getconf <<'END'
echo 0
END
stand_in bin/date <<'END'
echo >>"$TOP/ticks"
echo "$((1700000000 + 3 * $(wc -l <"$TOP/ticks")))000000000 00:00:00"
END
name=qrun-$1-any
mkdir "$name"
echo text | tee "$name/LICENSE" >"$name/THIRD-PARTY-LICENSES.txt"
stand_in "$name/qrun" <<'END'
[ "$1" != --version ] || { echo "qrun $VERSION"; exit; }
mkdir -p "$QRUN_HOME/daemon"
cp "$TOP/plist" "$QRUN_HOME/daemon/launchd.plist"
echo 0 >"$QRUN_HOME/daemon/pueue.pid"
echo "a job ran"
exit 7
END
cp "$name/qrun" bin/qrun
COPYFILE_DISABLE=1 tar -czf "$name.tar.gz" "$name"
shasum -a 256 "$name.tar.gz" >"$name.tar.gz.sha256"
"#;

/// Starts `$@` only if it would find the stand-in.
const GUARD: &str = r#"
found=$(command -v launchctl)
[ "$found" = "$TOP/bin/launchctl" ] || { echo "this is not the stand-in: $found" >&2; exit 99; }
exec "$@""#;

const NOT_THE_REAL_ONE: &str =
    r#"(version 1)(allow default)(deny process-exec (literal "/bin/launchctl"))"#;

struct Trial {
    dir: PathBuf,
}

impl Trial {
    fn new(name: &str) -> Trial {
        let dir = std::env::temp_dir().join(format!("qrun-unload-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let trial = Trial { dir };
        let mut c = trial.command("sh");
        c.args(["-euc", SET_UP, "sh", env!("CARGO_PKG_VERSION")]);
        let o = c.output().unwrap();
        assert!(o.status.success(), "{o:?}");
        trial
    }

    fn command(&self, program: &str) -> Command {
        let mut c = Command::new(program);
        c.env_clear()
            .env("PATH", format!("{}/bin:/usr/bin:/bin", self.dir.display()))
            .env("HOME", &self.dir)
            .env("TMPDIR", &self.dir)
            .env("TOP", &self.dir)
            .env("VERSION", env!("CARGO_PKG_VERSION"))
            .current_dir(&self.dir);
        c
    }

    /// Runs the script after its qrun has left this definition, and returns what it asked of `launchctl`.
    fn calls(&self, args: &[&str], plist: &str, user: &str) -> (Output, Vec<String>) {
        let calls = self.dir.join("calls");
        std::fs::write(&calls, "").unwrap();
        std::fs::write(self.dir.join("plist"), plist).unwrap();
        let mut c = self.command("perl");
        c.args(["-e", "alarm 60; exec @ARGV or die"]);
        if cfg!(target_os = "macos") {
            c.args(["sandbox-exec", "-p", NOT_THE_REAL_ONE]);
        }
        c.args(["sh", "-c", GUARD, "sh"]).args(args);
        // A signal to its process group must not reach the tests.
        c.env("USER_ID", user).process_group(0);
        let o = c.output().unwrap();
        assert_ne!(o.status.code(), Some(99), "{o:?}");
        let calls = std::fs::read_to_string(calls).unwrap();
        (o, calls.lines().map(String::from).collect())
    }
}

impl Drop for Trial {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// The clean-up of a script, which ends with `code`, unloads the daemon with a full label and nothing else.
fn unloads_only_a_daemon(name: &str, args: impl Fn(&Path) -> [String; 3], code: i32) {
    let t = Trial::new(name);
    let args = args(&t.dir);
    let args = args.each_ref().map(String::as_str);
    let labelled = |label: &str| format!("<key>Label</key><string>{label}</string>\n");
    let full = labelled(FULL);
    for (plist, user) in [
        ("<dict></dict>\n", "54321"),
        (&labelled(""), "54321"),
        (&labelled(" "), "54321"),
        (&labelled("dev.qrun.daemon."), "54321"),
        (&labelled("com.example.other"), "54321"),
        (&labelled(&format!("{FULL} x")), "54321"),
        (&format!("{full}{full}"), "54321"),
        (&full, ""),
    ] {
        let (o, calls) = t.calls(&args, plist, user);
        assert_eq!(calls, [""; 0], "{plist:?} of user {user:?}: {o:?}");
        assert_eq!(o.status.code(), Some(code), "{plist:?}: {o:?}");
        let said = String::from_utf8_lossy(&o.stderr).into_owned();
        assert!(said.contains(": nothing unloaded\n"), "{plist:?}: {said}");
    }
    let (o, calls) = t.calls(&args, &full, "54321");
    let both = ["gui", "user"].map(|domain| format!("bootout {domain}/54321/{FULL}"));
    assert_eq!(calls, both, "{o:?}");
    assert_eq!(o.status.code(), Some(code), "{o:?}");
}

fn script(name: &str) -> String {
    format!("{}/scripts/{name}", env!("CARGO_MANIFEST_DIR"))
}

/// The stand-in for qrun runs no benchmark, so the demo itself fails, and then it cleans up.
#[test]
fn the_demo_unloads_only_its_daemon() {
    let args = |top: &Path| {
        let qrun = top.join("bin/qrun").display().to_string();
        ["sh".into(), script("overlap-demo.sh"), qrun]
    };
    unloads_only_a_daemon("demo", args, 1);
}

#[test]
fn the_release_unloads_only_its_daemon() {
    let args = |top: &Path| {
        let archive = format!("qrun-{}-any.tar.gz", env!("CARGO_PKG_VERSION"));
        let archive = top.join(archive).display().to_string();
        // `sh` is left out: the script is a program of its own.
        [script("release"), "try".into(), archive]
    };
    unloads_only_a_daemon("release", args, 0);
}

/// What stands on the line above a call: the way out for a label that is none.
const CHECK: &str = "*[!0-9a-f:]*)";

/// The numbers of the lines that call it with neither a label of qrun written out nor the check. A text that only names
/// the command is no call. A Rust file has to leave it to `launch::unload`.
fn unchecked(text: &str) -> Vec<usize> {
    let mut found = vec![];
    let mut above = "";
    for (n, line) in text.lines().enumerate() {
        let target = line.split_once("launchctl bootout ").map(|(_, t)| t.trim());
        let is_call = |t: &str| {
            let t = t.trim_start_matches(['"', '\'']);
            let starts = ["$", "gui/", "user/", "system", "\\"];
            starts.iter().any(|s| t.starts_with(s)) && !t.contains("/dev.qrun.")
        };
        let of_rust = line.contains("\"bootout\"");
        if of_rust || target.is_some_and(is_call) && !above.contains(CHECK) {
            found.push(n + 1);
        }
        above = line;
    }
    found
}

fn files(path: &Path, all: &mut Vec<PathBuf>) {
    if path.is_dir() {
        for entry in std::fs::read_dir(path).unwrap() {
            files(&entry.unwrap().path(), all);
        }
    } else {
        all.push(path.to_path_buf());
    }
}

#[test]
fn every_call_in_the_repository_has_the_check() {
    let mut all = vec![];
    for place in ["scripts", "tests", "docs", ".github", "README.md"] {
        files(&Path::new(env!("CARGO_MANIFEST_DIR")).join(place), &mut all);
    }
    let mut faults = vec![];
    for file in all {
        let text = std::fs::read(&file).unwrap();
        for line in unchecked(&String::from_utf8_lossy(&text)) {
            faults.push(format!("{}:{line}", file.display()));
        }
    }
    assert!(
        faults.is_empty(),
        "with an empty label this command ends the login session of the user: write a label dev.qrun.… out, or \
         check it on the line above as `clean` in scripts/overlap-demo.sh does, or call `launch::unload`: {faults:#?}"
    );
}

#[test]
fn a_call_without_the_check_is_found() {
    let call = |target: &str| unchecked(&format!("first\nlaunchctl bootout {target}\n"));
    for target in [
        "\"gui/$(id -u)/$label\"",
        "gui/501/",
        "$target",
        "\"$domain/$uid/$label\" 2>/dev/null",
        "gui/<uid>/<label>",
        "\\",
    ] {
        assert_eq!(call(target), [2], "{target}");
    }
    for target in [
        "gui/$(id -u)/dev.qrun.pueued",
        "\"gui/$uid/dev.qrun.daemon.$hex\"",
    ] {
        assert_eq!(call(target), [0; 0], "{target}");
    }
    assert_eq!(unchecked("`launchctl bootout` of that one"), [0; 0]);
    assert_eq!(unchecked("`launchctl bootout LABEL` in prose"), [0; 0]);
    let target = "\"$domain/$uid/$label\" ;;";
    let checked = format!("'' | {CHECK} ;;\n*) launchctl bootout {target}");
    assert_eq!(unchecked(&checked), [0; 0]);
    assert_eq!(unchecked("launchctl(&[\"bootout\", &t]);"), [1]);
}
