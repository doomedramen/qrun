//! Runs `install.sh`, as `scripts/release installer` writes it, on archives with a stand-in for `qrun` ("The install
//! script" in docs/architecture.md). It sees only the programs that a test puts on its `PATH`. The release workflow
//! runs it on the real archives. Needs `shasum`.
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::process::{Command, Output};

const TOOLS: &str =
    "cp curl find grep gzip mkdir mktemp mv rm rmdir sh sha256sum shasum sysctl tar uname wget";

/// For the scripts of the tests: `fake TOOL BODY` puts a script in the place of a tool.
const FAKE: &str = r#"fake() {
    rm -f "bin/$1"
    printf '#!/bin/sh\n%s\n' "$2" >"bin/$1"
    chmod 755 "bin/$1"
}
"#;

struct Trial {
    dir: PathBuf,
}

impl Trial {
    /// `dist` with the four archives of version 1.2.3 and `install.sh`, `bin` with the tools, and an empty `home`.
    /// The `qrun` of an archive prints the target that it is for.
    fn new(name: &str) -> Trial {
        let dir = std::env::temp_dir().join(format!("qrun-install-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let trial = Trial {
            dir: dir.canonicalize().unwrap(),
        };
        // Files that a test starts are written by a shell for the reason in tests/q.rs.
        trial.sh(
            r#"mkdir home bin dist scripts
            for tool in $2; do
                if there=$(command -v "$tool"); then ln -s "$there" "bin/$tool"; fi
            done
            cp "$1/release" "$1/install.sh" scripts
            printf '[package]\nversion = "1.2.3"\n' >Cargo.toml
            for system in apple-darwin unknown-linux-musl; do
                for target in "aarch64-$system" "x86_64-$system"; do
                    name=qrun-1.2.3-$target
                    mkdir "$name"
                    printf '#!/bin/sh\n[ "$1" != --version ] || { echo "qrun 1.2.3"; exit; }\necho %s\n' \
                        "$target" >"$name/qrun"
                    chmod 755 "$name/qrun"
                    tar -cf - "$name" | gzip >"dist/$name.tar.gz"
                    (cd dist && shasum -a 256 "$name.tar.gz" >"$name.tar.gz.sha256")
                done
            done
            scripts/release installer dist"#,
            &[concat!(env!("CARGO_MANIFEST_DIR"), "/scripts"), TOOLS],
        );
        trial
    }

    /// The same once more, in a directory of its own.
    fn copy(&self, name: &str) -> Trial {
        let copy = Trial {
            dir: self.dir.with_extension(name),
        };
        self.sh("cp -R . \"$1\"", &[copy.dir.to_str().unwrap()]);
        copy
    }

    fn sh(&self, script: &str, args: &[&str]) -> String {
        let mut c = Command::new("sh");
        c.args(["-euc", &format!("{FAKE}{script}"), "sh"])
            .args(args);
        let o = c.current_dir(&self.dir).output().unwrap();
        assert!(o.status.success(), "{script}: {o:?}");
        String::from_utf8(o.stdout).unwrap()
    }

    fn path(&self, name: &str) -> String {
        self.dir.join(name).to_str().unwrap().to_owned()
    }

    /// The installer with nothing in its environment but `PATH`, `HOME` and where the archives are.
    fn command(&self) -> Command {
        let mut c = Command::new("/bin/sh");
        c.arg("dist/install.sh")
            .env_clear()
            .env("PATH", self.path("bin"))
            .env("HOME", self.path("home"))
            .env("QRUN_INSTALL_FROM", self.path("dist"))
            .current_dir(&self.dir);
        c
    }

    /// Everything in `home`, with the inodes.
    fn home(&self) -> String {
        self.sh("find home -exec ls -di {} \\; | sort", &[])
    }
}

impl Drop for Trial {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn said(o: &Output) -> String {
    String::from_utf8([&o.stdout[..], &o.stderr[..]].concat()).unwrap()
}

/// It fails, its last line is `reason`, and `home` is as it was.
fn refuses(t: &Trial, c: &mut Command, reason: &str) {
    let before = t.home();
    let o = c.output().unwrap();
    assert_eq!(o.status.code(), Some(1), "{reason}: {o:?}");
    let said = said(&o);
    let last = said.lines().last().unwrap_or_default();
    assert!(
        last.starts_with("qrun was not installed: ") && last.contains(reason),
        "{reason}: {o:?}"
    );
    assert_eq!(t.home(), before, "{reason}: {o:?}");
}

#[test]
fn installs_the_build_for_the_system() {
    let t = Trial::new("system");
    let uname = r#"fake uname "case \$1 in -s) echo $1 ;; -m) echo $2 ;; esac""#;
    // The last column is what macOS says about Apple Silicon; under Rosetta, `uname` says x86_64.
    for (system, cpu, arm64, target) in [
        ("Darwin", "arm64", "echo 1", "aarch64-apple-darwin"),
        ("Darwin", "x86_64", "echo 1", "aarch64-apple-darwin"),
        ("Darwin", "x86_64", "echo 0", "x86_64-apple-darwin"),
        ("Darwin", "x86_64", "exit 1", "x86_64-apple-darwin"),
        ("Linux", "aarch64", "exit 1", "aarch64-unknown-linux-musl"),
        ("Linux", "x86_64", "exit 1", "x86_64-unknown-linux-musl"),
    ] {
        t.sh(uname, &[system, cpu]);
        t.sh("fake sysctl \"$1\"", &[arm64]);
        let o = t.command().output().unwrap();
        assert!(o.status.success(), "{system} {cpu}: {o:?}");
        assert_eq!(
            t.sh("ls -A home home/.local home/.local/bin", &[]),
            "home:\n.local\n\nhome/.local:\nbin\n\nhome/.local/bin:\nqrun\n"
        );
        let installed = t.sh("home/.local/bin/qrun target", &[]);
        assert_eq!(installed.trim(), target);
    }
    for (system, cpu) in [("FreeBSD", "amd64"), ("Linux", "riscv64")] {
        t.sh(uname, &[system, cpu]);
        let reason = format!("for {system} on {cpu}. With Rust: cargo install --locked qrun");
        refuses(&t, &mut t.command(), &reason);
    }
    for system in ["MINGW64_NT-10.0-26100", "MSYS_NT-10.0", "CYGWIN_NT-10.0"] {
        t.sh(uname, &[system, "x86_64"]);
        let reason = "qrun was not installed: Windows is not supported";
        refuses(&t, &mut t.command(), reason);
        assert!(!said(&t.command().output().unwrap()).contains("cargo"));
    }
}

#[test]
fn after_a_failure_all_is_as_before() {
    // What is wrong, and what the installer says.
    let any_time = [
        (
            "for f in dist/*.gz; do echo x >>$f; done",
            "the checksum of",
        ),
        ("rm dist/*.gz", "could not get"),
        ("rm -f bin/sha256sum bin/shasum", "neither sha256sum nor"),
        ("fake sha256sum 'exit 1'", "sha256sum does not work"),
        ("fake sha256sum :", "the checksum of"),
        ("fake tar 'exit 1'", "could not unpack"),
        // `tar -xzf ARCHIVE -C FOLDER NAME/qrun` leaves a program that does not start.
        (
            r#"fake tar 'mkdir "$4/${5%/qrun}"; echo "exit 1" >"$4/$5"; /bin/chmod +x "$4/$5"'"#,
            "does not start",
        ),
        ("fake mv 'exit 1'", "could not put it into"),
        ("fake cp 'kill -TERM $PPID'", "it was stopped"),
        (
            "fake mv 'kill -TERM $PPID; exit 1'",
            "could not put it into",
        ),
    ];
    let old = "mkdir -p home/.local/bin; echo old >home/.local/bin/qrun";
    let mut cases: Vec<(String, &str)> = Vec::new();
    for (wrong, reason) in any_time {
        cases.push((wrong.to_owned(), reason));
        cases.push((format!("{old}; {wrong}"), reason));
    }
    for (wrong, reason) in [
        ("mkdir -p home/.local/bin/qrun", "is a folder"),
        (
            "mkdir -p home/.local/bin; ln -s /bin/sh home/.local/bin/qrun",
            "is a link",
        ),
        (
            "mkdir -p home/.local/bin; ln -s /bin home/.local/bin/qrun",
            "is a link",
        ),
        (
            "mkdir -p home/.local/bin; chmod 555 home/.local/bin",
            "could not write into",
        ),
        ("chmod 555 home", "could not make the folder"),
        ("echo a file >home/.local", "could not make the folder"),
    ] {
        cases.push((wrong.to_owned(), reason));
    }
    let fresh = Trial::new("failure");
    for (number, (wrong, reason)) in cases.iter().enumerate() {
        let t = fresh.copy(&number.to_string());
        t.sh(wrong, &[]);
        refuses(&t, &mut t.command(), reason);
    }

    let t = fresh;
    refuses(&t, t.command().arg("--help"), "takes no arguments");
    refuses(&t, t.command().env_remove("HOME"), "HOME is not set");
    let relative = &mut t.command();
    refuses(&t, relative.env("QRUN_INSTALL_DIR", "bin"), "full path");
    let root = &mut t.command();
    let reason = "/ is not a folder for programs";
    refuses(&t, root.env("QRUN_INSTALL_DIR", "/"), reason);
    // Names that go wrong in PATH or in the line for it, also in a HOME. Nothing is fetched, and one line is said.
    t.sh("fake cp 'echo it was fetched >&2; exit 1'", &[]);
    for odd in ["`id`", "$HOME", "\"", "\\c", "a:b", "a\nb", "a\n"] {
        let folder = t.path(&format!("home/{odd}"));
        for name in ["QRUN_INSTALL_DIR", "HOME"] {
            let mut c = t.command();
            c.env(name, &folder);
            refuses(&t, &mut c, "a folder on PATH cannot have");
            assert_eq!(said(&c.output().unwrap()).lines().count(), 1, "{odd:?}");
        }
    }
}

#[test]
fn a_signal_while_the_program_is_put_in_place_is_too_late() {
    let t = Trial::new("late");
    for signal in ["HUP", "INT", "PIPE", "TERM"] {
        for moved_first in [true, false] {
            let body = if moved_first {
                format!("/bin/mv \"$@\" && kill -{signal} $PPID")
            } else {
                format!("kill -{signal} $PPID; /bin/mv \"$@\"")
            };
            t.sh("fake mv \"$1\"", &[&body]);
            let o = t.command().output().unwrap();
            assert!(o.status.success() && o.stderr.is_empty(), "{body}: {o:?}");
            assert_eq!(t.sh("ls -A home/.local/bin", &[]), "qrun\n", "{body}");
            t.sh("rm -r home/.local", &[]);
        }
    }
}

#[test]
fn a_script_that_is_cut_off_does_nothing() {
    let t = Trial::new("cut");
    let whole = std::fs::read_to_string(t.path("dist/install.sh")).unwrap();
    let call = whole.trim_end().rfind('\n').unwrap() + 1;
    assert_eq!(&whole[call..], "main \"$@\"\n");
    // The end and the middle of each line before the call, and the call before it is one.
    let mut cuts = Vec::new();
    let mut start = 0;
    for line in whole[..call].split_inclusive('\n') {
        cuts.extend([start + line.len() / 2, start + line.len()]);
        start += line.len();
    }
    cuts.extend(call + 1..call + "main".len());
    for cut in cuts {
        std::fs::write(t.path("dist/install.sh"), &whole.as_bytes()[..cut]).unwrap();
        let o = t.command().output().unwrap();
        assert!(!t.dir.join("home/.local").exists(), "{cut}: {o:?}");
        assert!(o.stdout.is_empty(), "{cut}: {o:?}");
    }
}

#[test]
fn it_ends_with_the_next_step() {
    let t = Trial::new("end");
    let (dir, bin) = (t.path("home/.local/bin"), t.path("bin"));
    let installed = format!("qrun 1.2.3 is installed: {dir}/qrun\n");
    let try_it = format!("{installed}Try it: qrun run -- echo hello\n");
    let line = format!("export PATH=\"{dir}:$PATH\"\n");
    let not_there = |files: &str| {
        format!("{installed}That folder is not on your PATH. Put this line at the end of {files}, then restart terminals and agents:\n{line}")
    };
    let check = |path: &str, shell: &str, want: &str| {
        let mut c = t.command();
        let o = c.env("PATH", path).env("SHELL", shell).output().unwrap();
        assert!(o.status.success(), "{path} {shell}: {o:?}");
        assert_eq!(said(&o), want, "{path} {shell}");
    };
    check(&format!("{bin}:{dir}"), "/bin/zsh", &try_it);
    check(&format!("{bin}:{dir}/"), "/bin/zsh", &try_it);
    let zsh = "both ~/.zshenv and ~/.zprofile (make them if they are not there)";
    check(&bin, "/bin/zsh", &not_there(zsh));
    check(
        &bin,
        "/usr/bin/fish",
        &not_there("~/.config/fish/config.fish (make it if it is not there)"),
    );
    check(
        &bin,
        "/bin/dash",
        &not_there("~/.profile (make it if it is not there)"),
    );
    // A login bash reads the first of these that is there. Without SHELL, as in many containers, it can be bash too.
    for login in [".profile", ".bash_login", ".bash_profile"] {
        t.sh("touch \"home/$1\"", &[login]);
        let bash = format!("both ~/.bashrc and ~/{login} (make them if they are not there)");
        check(&bin, "/bin/bash", &not_there(&bash));
        check(&bin, "", &not_there(&bash));
    }
    t.sh("fake qrun :", &[]);
    let other = format!("{installed}But the command qrun is still another one, {bin}/qrun. Remove that, or put this line at the end of {zsh}, then restart terminals and agents:\n{line}");
    check(&format!("{bin}:{dir}"), "/bin/zsh", &other);
    check(&format!("{dir}:{bin}"), "/bin/zsh", &try_it);

    // A folder that somebody names, without a HOME.
    let named = t.path("home/a folder");
    let mut c = t.command();
    c.env("QRUN_INSTALL_DIR", format!("{named}/"))
        .env_remove("HOME");
    let o = c.output().unwrap();
    assert!(o.status.success(), "{o:?}");
    let first = format!("qrun 1.2.3 is installed: {named}/qrun\n");
    assert!(said(&o).starts_with(&first), "{o:?}");
}

/// zsh reads its files in the folder in `ZDOTDIR`, but `~/.zshenv` first if that is what sets it.
#[test]
fn it_names_the_files_that_zsh_reads_with_zdotdir() {
    let t = Trial::new("zdotdir");
    let home = t.path("home");
    let says = |zdotdir: &str, files: &str| {
        let mut c = t.command();
        c.env("SHELL", "/bin/zsh").env("ZDOTDIR", zdotdir);
        let o = c.output().unwrap();
        let want = format!(" at the end of both {files} (make them if they are not there), ");
        assert!(
            o.status.success() && said(&o).contains(&want),
            "{zdotdir}: {o:?}"
        );
    };
    let (below, beside) = (format!("{home}/my zsh/"), format!("{home}2"));
    let (own, other) = ("~/.zshenv", format!("{beside}/.zprofile"));
    for same in ["", &home, &format!("{home}/"), "relative"] {
        says(same, &format!("{own} and ~/.zprofile"));
    }
    // It was set before zsh began, so zsh does not read ~/.zshenv, whether it is there or not.
    for _ in 0..2 {
        says(&below, "~/my zsh/.zshenv and ~/my zsh/.zprofile");
        says(&beside, &format!("{beside}/.zshenv and {other}"));
        t.sh("echo '. \"$HOME/.cargo/env\"' >home/.zshenv", &[]);
    }
    t.sh("echo 'export ZDOTDIR=x' >home/.zshenv", &[]);
    says(&below, &format!("{own} and ~/my zsh/.zprofile"));
    says(&beside, &format!("{own} and {other}"));
    says("", &format!("{own} and ~/.zprofile"));

    // Without a HOME, nothing is below it.
    let mut c = t.command();
    c.env("SHELL", "/bin/zsh").env("ZDOTDIR", &beside);
    c.env("QRUN_INSTALL_DIR", t.path("home/a"))
        .env_remove("HOME");
    let text = said(&c.output().unwrap());
    assert!(
        text.contains(&format!(" both {beside}/.zshenv and {other} ")),
        "{text}"
    );
}

/// Does what the last two lines of the installer say, with this in its environment.
fn follow_the_advice(t: &Trial, dir: &str, env: &[(&str, &str)]) {
    let mut c = t.command();
    c.env("QRUN_INSTALL_DIR", dir).envs(env.iter().copied());
    let o = c.output().unwrap();
    assert!(o.status.success(), "{o:?}");
    let text = said(&o);
    let mut lines = text.lines().rev();
    let (line, advice) = (lines.next().unwrap(), lines.next().unwrap());
    let files: Vec<&str> = advice
        .split([' ', ',', ':'])
        .filter_map(|word| word.strip_prefix("~/"))
        .collect();
    assert!(!files.is_empty(), "{text}");
    for file in files {
        t.sh(
            r#"mkdir -p "$(dirname "home/$1")"; printf '%s\n' "$2" >>"home/$1""#,
            &[file, line],
        );
    }
}

/// What a command prints in a shell that is started this way, with nothing of ours in its `PATH`.
fn shell_prints(t: &Trial, shell: &str, how: &str, command: &str, env: &[(&str, &str)]) -> String {
    let o = Command::new(shell)
        .args([how, &format!("echo it-begins; {command}; echo it-ends")])
        .env_clear()
        .env("HOME", t.path("home"))
        .env("PATH", "/usr/bin:/bin")
        .envs(env.iter().copied())
        .output()
        .unwrap();
    // The files of the system can print something too: Ubuntu's bash.bashrc has a hint about sudo.
    let printed = String::from_utf8_lossy(&o.stdout);
    let found = printed
        .split_once("it-begins\n")
        .and_then(|(_, rest)| rest.split_once("it-ends"));
    let (found, _) = found.unwrap_or_else(|| panic!("{shell} {how}: {o:?}"));
    found.trim_end().to_string()
}

fn is_here(shell: &str) -> bool {
    let there = Command::new(shell).args(["-c", ":"]).output();
    there.is_ok_and(|o| o.status.success())
}

/// Whoever does what the last two lines say finds it: in a new terminal (`-ic`), in a login shell and in that of an
/// agent. `bash -c` reads no file, so it has the `PATH` of what started it. Shells that are not here are left out.
#[test]
fn the_shells_find_it_after_the_advice() {
    let fresh = Trial::new("advice");
    let mut tried = 0;
    for (shell, hows) in [
        ("bash", &["-lc", "-ic"][..]),
        ("zsh", &["-c", "-lc", "-ic"]),
        ("fish", &["-c", "-lc", "-ic"]),
    ] {
        if !is_here(shell) {
            continue;
        }
        let t = fresh.copy(shell);
        let dir = t.path("home/it's a folder");
        follow_the_advice(&t, &dir, &[("SHELL", &format!("/bin/{shell}"))]);
        for how in hows {
            let found = shell_prints(&t, shell, how, "command -v qrun", &[]);
            assert_eq!(found, format!("{dir}/qrun"), "{shell} {how}");
        }
        tried += 1;
    }
    assert!(tried > 0, "no shell here");
}

/// Also with the files of zsh elsewhere, it comes before another `qrun`: in a login shell macOS puts the folders of the
/// system in front after `.zshenv`.
#[test]
fn zsh_looks_there_first_after_the_advice_with_zdotdir() {
    if !is_here("zsh") {
        return;
    }
    let fresh = Trial::new("zdotdir-advice");
    let set = "export ZDOTDIR=\"$HOME/zsh\"\n";
    for (name, zshenv) in [
        ("file", Some(set)),
        ("before", None),
        ("stale", Some(":\n")),
    ] {
        let t = fresh.copy(name);
        let (dir, zdotdir) = (t.path("home/bin"), t.path("home/zsh"));
        if let Some(text) = zshenv {
            std::fs::write(t.path("home/.zshenv"), text).unwrap();
        }
        let env = [("ZDOTDIR", &*zdotdir)];
        follow_the_advice(&t, &dir, &[("SHELL", "/bin/zsh"), env[0]]);
        // Where a file sets it, a new shell does not have it yet.
        let env = if zshenv == Some(set) { &[][..] } else { &env };
        for how in ["-c", "-lc", "-ic"] {
            let first = shell_prints(&t, "zsh", how, "echo \"${PATH%%:*}\"", env);
            assert_eq!(first, dir, "{name} {how}");
        }
    }
}

/// Answers each request for `/whole/FILE` with the file in `dist`, for `/half/FILE` with the first half of it, and
/// every other one with 404. Returns the address.
fn serve(dist: PathBuf) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            let mut request = Vec::new();
            let mut byte = [0];
            while !request.ends_with(b"\r\n\r\n") && matches!(stream.read(&mut byte), Ok(1)) {
                request.push(byte[0]);
            }
            let request = String::from_utf8(request).unwrap();
            let path = request.split(' ').nth(1).unwrap_or_default();
            let (kind, name) = path[1..].split_once('/').unwrap_or_default();
            let (status, body) = match std::fs::read(dist.join(name)) {
                Ok(body) if kind != "none" => ("200 OK", body),
                _ => ("404 Not Found", Vec::new()),
            };
            let sent = if kind == "half" {
                body.len() / 2
            } else {
                body.len()
            };
            let head = format!(
                "HTTP/1.0 {status}\r\nContent-Length: {}\r\n\r\n",
                body.len()
            );
            let _ = stream.write_all(&[head.as_bytes(), &body[..sent]].concat());
        }
    });
    address
}

#[test]
fn downloads_with_curl_or_wget() {
    let t = Trial::new("download");
    let address = serve(t.dir.join("dist"));
    let from = |kind: &str| format!("{address}/{kind}");
    for (tool, other) in [("curl", "wget"), ("wget", "curl")] {
        if !t.dir.join("bin").join(tool).exists() {
            assert_ne!(tool, "curl", "this test needs curl");
            continue;
        }
        t.sh("[ ! -e bin/$1 ] || mv bin/$1 $1", &[other]);
        for kind in ["none", "half"] {
            let mut c = t.command();
            c.env("QRUN_INSTALL_FROM", from(kind));
            refuses(&t, &mut c, "could not get http://");
        }
        let mut c = t.command();
        let o = c.env("QRUN_INSTALL_FROM", from("whole")).output().unwrap();
        assert!(o.status.success(), "{tool}: {o:?}");
        t.sh("[ ! -e $1 ] || mv $1 bin/$1; rm -r home/.local", &[other]);
    }
    t.sh("rm -f bin/curl bin/wget", &[]);
    let mut c = t.command();
    c.env("QRUN_INSTALL_FROM", from("whole"));
    refuses(&t, &mut c, "neither curl nor wget");
}
