//! Every feature doc ends with "Works when", and the tests named there exist. How it is written:
//! `docs/README.md`, "Writing a doc". And the README shows the text that `qrun instructions` prints.
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

const HEADING: &str = "## Works when";
/// The file of a test, where the paragraph names no other one before it.
const FILE: &str = "tests/integration.rs";

/// A Rust source without its comments and without what is in its strings. The lines stay.
fn code(source: &str) -> String {
    let mut code = String::new();
    let mut rest = source;
    // How long the thing at the start of `rest` is, up to and with `end`.
    let through = |rest: &str, from: usize, end: &str| {
        let found = rest[from..].find(end);
        found.map_or(rest.len(), |at| from + at + end.len())
    };
    while let Some(c) = rest.chars().next() {
        let after_a_word = code.ends_with(|c: char| c == '_' || c.is_alphanumeric());
        let raw = rest.trim_start_matches('b').strip_prefix('r');
        let raw = raw.filter(|r| !after_a_word && r.trim_start_matches('#').starts_with('"'));
        let length = if rest.starts_with("//") {
            rest.find('\n').unwrap_or(rest.len())
        } else if rest.starts_with("/*") {
            // One comment can stand in another.
            let (mut at, mut depth) = (2, 1);
            while depth > 0 && at < rest.len() {
                let two = rest.as_bytes().get(at..at + 2);
                match two {
                    Some(b"/*") => depth += 1,
                    Some(b"*/") => depth -= 1,
                    _ => at -= 1,
                }
                at += 2;
            }
            at.min(rest.len())
        } else if let Some(raw) = raw {
            let hashes = &raw[..raw.find('"').unwrap()];
            let from = rest.len() - raw.len() + hashes.len() + 1;
            through(rest, from, &format!("\"{hashes}"))
        } else if c == '"' || rest.starts_with("'\\") {
            let mut escaped = false;
            let end = rest.char_indices().skip(1).find(|(_, now)| {
                let ends = !escaped && *now == c;
                escaped = !escaped && *now == '\\';
                ends
            });
            end.map_or(rest.len(), |(at, _)| at + 1)
        } else if c == '\'' && rest.chars().nth(2) == Some('\'') {
            through(rest, 1 + rest[1..].chars().next().unwrap().len_utf8(), "'")
        } else {
            code.push(c);
            rest = &rest[c.len_utf8()..];
            continue;
        };
        let lines = rest[..length].matches('\n').count();
        code.extend(std::iter::repeat_n('\n', lines));
        rest = &rest[length..];
    }
    code
}

/// The names of the tests in a source file that `cargo test` runs.
fn tests(source: &str) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    let (mut marked, mut ignored) = (false, false);
    // How many brackets of an attribute are open.
    let mut open = 0;
    for line in code(source).lines().map(str::trim) {
        if open > 0 || line.starts_with("#[") {
            marked |= line.starts_with("#[test]");
            ignored |= line.contains("ignore");
            open += line.matches('[').count();
            open -= line.matches(']').count();
        } else if let Some(rest) = line.strip_prefix("fn ") {
            if std::mem::take(&mut marked) && !ignored {
                names.extend(rest.split('(').next().map(String::from));
            }
            ignored = false;
        }
    }
    names
}

/// What is wrong with "Works when" in this doc. `read` gives the text of a source file.
fn faults(doc: &str, text: &str, read: impl Fn(&str) -> Option<String>) -> Vec<String> {
    let last = text.lines().rfind(|l| l.starts_with("## "));
    if last != Some(HEADING) {
        return vec![format!("{doc} does not end with \"Works when\"")];
    }
    let (_, section) = text.rsplit_once(HEADING).unwrap();
    let is_name = |word: &str| {
        let plain = |c: char| c == '_' || c.is_ascii_lowercase() || c.is_ascii_digit();
        word.contains('_') && word.chars().all(plain)
    };
    let mut faults = vec![];
    let mut found = 0;
    let mut known = BTreeMap::new();
    for paragraph in section.split("\n\n") {
        let mut file = FILE;
        // What stands between two backticks is every second part.
        for word in paragraph.split('`').skip(1).step_by(2) {
            if word.ends_with(".rs") {
                file = word;
            } else if is_name(word) {
                let known = known
                    .entry(file)
                    .or_insert_with(|| tests(&read(file).unwrap_or_default()));
                match known.contains(word) {
                    true => found += 1,
                    false => faults.push(format!(
                        "{doc} names {word}, which is no test that runs in {file}"
                    )),
                }
            }
        }
    }
    if found == 0 {
        faults.push(format!("\"Works when\" in {doc} names no test"));
    }
    faults
}

#[test]
fn every_feature_doc_names_tests_that_exist() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let read = |file: &str| std::fs::read_to_string(root.join(file)).ok();
    let mut docs = 0;
    let mut all = vec![];
    for entry in std::fs::read_dir(root.join("docs/features")).unwrap() {
        let path = entry.unwrap().path();
        if path.extension() != Some("md".as_ref()) {
            continue;
        }
        let doc = path.file_name().unwrap().to_str().unwrap().to_string();
        let text = std::fs::read_to_string(&path).unwrap();
        all.extend(faults(&doc, &text, read));
        docs += 1;
    }
    assert!(docs >= 7, "only {docs} docs");
    assert!(all.is_empty(), "{}", all.join("\n"));
}

#[test]
fn a_missing_test_or_section_is_found() {
    let read = |file: &str| {
        let source = match file {
            FILE => "#[test]\nfn it_runs() {\n}\nfn a_helper() {}\n",
            "src/a.rs" => "    #[test]\n    #[cfg(unix)]\n    fn it_adds() {",
            _ => return None,
        };
        Some(source.to_string())
    };
    let check = |doc: &str, text: &str| faults(doc, text, read).join("; ");
    let good =
        "# a\n\n## Works when\n\n`it_runs`, `state.json`, `QRUN_HOME`. In `src/a.rs`: `it_adds`.\n";
    assert_eq!(check("a.md", good), "");
    assert_eq!(
        check("a.md", &good.replace("it_runs", "it_walks")),
        "a.md names it_walks, which is no test that runs in tests/integration.rs"
    );
    assert_eq!(
        check("a.md", &good.replace("it_runs", "a_helper")),
        "a.md names a_helper, which is no test that runs in tests/integration.rs"
    );
    // The file counts up to the end of the paragraph.
    assert_eq!(
        check("a.md", &format!("{good}\nMore: `it_adds`.\n")),
        "a.md names it_adds, which is no test that runs in tests/integration.rs"
    );
    let gone = good.replace("src/a.rs", "src/b.rs");
    assert_eq!(
        check("a.md", &gone),
        "a.md names it_adds, which is no test that runs in src/b.rs"
    );
    assert_eq!(
        check("a.md", "# a\n\n## Works when\n\nOne day.\n"),
        "\"Works when\" in a.md names no test"
    );
    let missing = "a.md does not end with \"Works when\"";
    assert_eq!(check("a.md", "# a\n"), missing);
    assert_eq!(check("a.md", &format!("{good}\n## More\n")), missing);
}

#[test]
fn a_test_that_does_not_run_is_no_test() {
    let source = r##"
        #[test]
        fn first() { let _ = ("/*", "\\", '"', '\'', r#"" /* "#, br"/*\"); }
        #[test]
        #[ignore]
        fn a() {}
        #[ignore = "slow"]
        #[test]
        fn b() {}
        #[test]
        #[cfg_attr(
            target_os = "macos",
            ignore
        )]
        fn c() {}
        /* /* */
        #[test]
        fn d() {}
        */
        // #[test]
        fn e() {}
        const TEXT: &str = "
        #[test]
        fn f() {}
        ";
        fn g<'a>(x: &'a str) -> &'a str { x } // /* "
        #[test]
        #[cfg(unix)] /* ignore */
        fn last() {}
    "##;
    let names: Vec<_> = tests(source).into_iter().collect();
    assert_eq!(names, ["first", "last"]);
}

/// The block for agents in the README, without its fence.
fn block(readme: &str) -> Option<&str> {
    let (_, rest) = readme.split_once("\n```markdown\n")?;
    let (block, _) = rest.split_once("\n```\n")?;
    Some(block)
}

/// The first line in which the README and `src/instructions.md` differ. A missing line is `None`.
fn difference(readme: &str, instructions: &str) -> Option<String> {
    let Some(block) = block(readme) else {
        return Some("README.md has no block that starts with ```markdown".into());
    };
    // The file ends with one newline, as every text file.
    let (mut shown, mut printed) = (block.split('\n'), instructions.split('\n'));
    if printed.next_back() != Some("") {
        return Some("src/instructions.md does not end with a newline".into());
    }
    let mut number = 0;
    loop {
        number += 1;
        match (shown.next(), printed.next()) {
            (None, None) => return None,
            (a, b) if a == b => {}
            (a, b) => {
                return Some(format!(
                    "line {number} of the block differs\n README.md:           {a:?}\n src/instructions.md: {b:?}"
                ))
            }
        }
    }
}

#[test]
fn the_readme_shows_the_instructions_that_qrun_prints() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let read = |file: &str| std::fs::read_to_string(root.join(file)).unwrap();
    let difference = difference(&read("README.md"), &read("src/instructions.md"));
    assert!(difference.is_none(), "{}", difference.unwrap());
}

#[test]
fn the_first_line_that_differs_is_named() {
    let readme = "# a\n\n```sh\nqrun\n```\n\n```markdown\n## b\n\n- c\n```\nd\n";
    let differs = |instructions: &str| difference(readme, instructions).unwrap_or_default();
    assert_eq!(differs("## b\n\n- c\n"), "");
    let changed = differs("## b\n\n- C\n");
    assert!(
        changed.starts_with("line 3 of the block differs\n"),
        "{changed}"
    );
    assert!(
        changed.contains("\"- c\"") && changed.contains("\"- C\""),
        "{changed}"
    );
    assert!(differs("## b\n\n- c\n- d\n").starts_with("line 4 "));
    assert!(differs("## b\n\n- c\n\n").starts_with("line 4 "));
    assert!(differs("## b\n").starts_with("line 2 "));
    assert!(differs("## b\n\n- c").contains("does not end with a newline"));
    assert!(difference("# a\n", "## b\n").unwrap().contains("no block"));
}
