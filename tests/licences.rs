//! Runs `scripts/licences` with stand-ins for cargo and rustc, on one crate in a directory of the test.
//! That it finds the texts of the real crates is checked by the CI ("CI" in docs/architecture.md).
//! Needs `jq` and `shasum`. Without them the script says so, and with it the test.
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const MIT: &str =
    "Copyright (c) 2020 Somebody\n\nPermission is hereby granted, free of charge, to any\n\
    person obtaining a copy of this software\n";
const ISC: &str =
    "// Copyright 2020 Somebody\n// provided that the above copyright notice and this\n\
    // permission notice appear in all copies.\n";
const MPL: &str = "1.1. \"Contributor\"\n    means each individual or legal entity\n";
/// A notice of the real `ring`, which is in `scripts/licence-texts/looked-at.txt`, and one that is not.
const READ: &str =
    "fn a() {}\n// Copyright 2018 Trent Clarke.\n// More of the same comment.\nfn b() {}\n";
const UNREAD: &str = "/*\n * Copyright 2018 Nobody Knows.\n */\n";
const POINTER: &str = "MIT License, see https://opensource.org/licenses/MIT\n";

struct Toolchain {
    dir: PathBuf,
}

impl Toolchain {
    fn new(name: &str) -> Toolchain {
        let dir = std::env::temp_dir().join(format!("qrun-licences-{name}-{}", std::process::id()));
        for (file, text) in [
            (
                "share/doc/rust/COPYRIGHT-library.html",
                "<p>std &#38;c &#60;x&#62;</p>",
            ),
            ("share/doc/rust/licenses/MIT.txt", "std MIT"),
            ("share/doc/rust/licenses/Unicode-3.0.txt", "std Unicode"),
            ("lib/rustlib/src/rust/library/libm/LICENSE.txt", "libm MIT"),
            (
                "lib/rustlib/src/rust/library/std/src/mpmc.rs",
                "// Copyright (c) 2019 The Crossbeam Project Developers\n",
            ),
        ] {
            write(&dir.join(file), text);
        }
        Toolchain { dir }
    }

    /// The script on a qrun with nothing but the crate `ring` 1.0.0, which has this licence and these files.
    fn run(&self, target: &str, licence: &str, files: &[(&str, &str)]) -> Output {
        let krate = self.dir.join("ring-1.0.0");
        let _ = std::fs::remove_dir_all(&krate);
        write(&krate.join("Cargo.toml"), "");
        for (file, text) in files {
            write(&krate.join(file), text);
        }
        let metadata = serde_json::json!({
            "workspace_members": ["own"],
            "packages": [
                {"id": "own", "name": "qrun", "version": "0.0.1", "license": "MIT", "source": null,
                 "manifest_path": "/nowhere/Cargo.toml"},
                {"id": "ring", "name": "ring", "version": "1.0.0", "license": licence,
                 "source": "registry+https://github.com/rust-lang/crates.io-index",
                 "manifest_path": krate.join("Cargo.toml")},
            ],
        });
        write(&self.dir.join("metadata"), &metadata.to_string());
        // Shell functions, so that no file has to be started that was only just written.
        let stand_ins = r#"
            cargo() { case $1 in
                tree) printf 'qrun v0.0.1 (/nowhere)\nring v1.0.0\n' ;;
                metadata) cat "$DIR/metadata" ;;
            esac; }
            rustc() { case $1 in --print) echo "$DIR" ;; -vV) echo "host: this" ;; -V) echo "rustc 1" ;; esac; }
            . "$0""#;
        Command::new("sh")
            .args(["-c", stand_ins])
            .arg(concat!(env!("CARGO_MANIFEST_DIR"), "/scripts/licences"))
            .arg(target)
            .env("DIR", &self.dir)
            .output()
            .unwrap()
    }
}

impl Drop for Toolchain {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn write(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

#[test]
fn the_texts_of_the_crates_and_of_rust_are_in_the_file() {
    let t = Toolchain::new("complete");
    for (licence, files) in [
        ("MIT", &[("LICENSE", MIT)][..]),
        ("Apache-2.0 / MIT", &[("LICENSE-MIT", MIT)]),
        (
            "(GPL-3.0 OR MIT) AND ISC",
            &[("COPYING", MIT), ("src/c/LICENSE", ISC)],
        ),
        ("MPL-2.0", &[("LICENSE.txt", MPL)]),
    ] {
        let o = t.run("some-target", licence, files);
        let out = String::from_utf8_lossy(&o.stdout);
        assert!(o.status.success(), "{licence}: {o:?}");
        assert!(out.contains(&format!("ring 1.0.0 ({licence}): text 1")));
        for (_, text) in files {
            assert!(out.contains(text), "{licence}: {out}");
        }
        for rust in [
            "std &c <x>",
            "std MIT",
            "std Unicode",
            "libm MIT",
            "The Crossbeam Project",
        ] {
            assert!(out.contains(rust), "{licence}: {out}");
        }
        let source = "https://static.crates.io/crates/ring/ring-1.0.0.crate";
        assert_eq!(out.contains(source), licence == "MPL-2.0", "{out}");
    }
}

#[test]
fn a_missing_text_is_an_error_and_no_file() {
    let t = Toolchain::new("missing");
    for (target, licence, files, message) in [
        ("some-target", "MIT", &[][..], "without a licence text"),
        (
            "some-target",
            "MIT",
            &[("LICENSE", POINTER)],
            "not among its files",
        ),
        (
            "some-target",
            "MIT AND ISC",
            &[("LICENSE", MIT)],
            "not among its files",
        ),
        (
            "some-target",
            "GPL-3.0",
            &[("LICENSE", MIT)],
            "not among its files",
        ),
        (
            "some-target",
            "MIT WITH more",
            &[("LICENSE", MIT)],
            "not among its files",
        ),
        ("some-linux-musl", "MIT", &[("LICENSE", MIT)], "libc.a"),
    ] {
        let o = t.run(target, licence, files);
        let err = String::from_utf8_lossy(&o.stderr);
        assert_eq!(o.status.code(), Some(1), "{licence}: {o:?}");
        assert!(o.stdout.is_empty(), "{licence}: {o:?}");
        assert!(err.contains(message), "{licence}: {err}");
    }
}

#[test]
fn a_notice_in_a_source_file_is_passed_on_once_somebody_has_read_it() {
    let t = Toolchain::new("notices");
    let files = [("LICENSE", MIT), ("src/a.rs", READ), ("tests/a.rs", UNREAD)];
    let o = t.run("some-target", "MIT", &files);
    let out = String::from_utf8_lossy(&o.stdout);
    assert!(o.status.success(), "{o:?}");
    assert!(out.contains("Copyright 2018 Trent Clarke.\n// More of the same comment.\n"));
    assert!(!out.contains("fn a()") && !out.contains("Nobody"), "{out}");

    let o = t.run("some-target", "MIT", &[("LICENSE", MIT), ("c/a.c", UNREAD)]);
    let err = String::from_utf8_lossy(&o.stderr);
    assert_eq!(o.status.code(), Some(1), "{o:?}");
    assert!(o.stdout.is_empty(), "{o:?}");
    for part in [
        "\nring: Copyright 2018 Nobody Knows.\n",
        "in ./c/a.c",
        "looked-at.txt",
    ] {
        assert!(err.contains(part), "{part}: {err}");
    }

    // Forms without the word copyright or a year, each on its own. The last two lines are none.
    let forms = [
        "License: GPL-3.0",
        "@license BSD-3-Clause",
        "GPLv2 or later",
        "MIT licensed",
        "Dual licensed as MIT and ISC",
        "Licensed to the ASF",
        "(c) Jane Doe",
    ];
    let source = format!("// {}\n// eggplant\n// f(c) Else\n", forms.join("\n\n// "));
    let o = t.run("some-target", "MIT", &[("LICENSE", MIT), ("a.rs", &source)]);
    let err = String::from_utf8_lossy(&o.stderr);
    let found: Vec<&str> = err
        .lines()
        .filter_map(|l| l.strip_prefix("ring: "))
        .collect();
    assert_eq!(found, forms.map(|f| f.trim_start_matches('@')), "{err}");

    std::fs::remove_dir_all(t.dir.join("lib")).unwrap();
    let o = t.run("some-target", "MIT", &[("LICENSE", MIT)]);
    let err = String::from_utf8_lossy(&o.stderr);
    assert_eq!(o.status.code(), Some(1), "{o:?}");
    assert!(err.contains("rustup component add rust-src"), "{err}");
}
