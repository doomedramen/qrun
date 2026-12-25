//! Every feature doc ends with "Works when", and the tests named there exist. How it is written:
//! `docs/README.md`, "Writing a doc".
use std::collections::BTreeSet;
use std::path::Path;

const HEADING: &str = "## Works when";
/// The file of a test, where the paragraph names no other one before it.
const FILE: &str = "tests/integration.rs";
/// Gets its section with the ticket `2026-12-24-tests-for-the-daemon.md`.
const NO_SECTION_YET: &str = "daemon.md";

/// The names of the tests in a source file.
fn tests(source: &str) -> BTreeSet<&str> {
    let mut names = BTreeSet::new();
    let mut marked = false;
    for line in source.lines().map(str::trim) {
        if line == "#[test]" {
            marked = true;
        } else if let Some(rest) = line.strip_prefix("fn ") {
            if std::mem::take(&mut marked) {
                names.extend(rest.split('(').next());
            }
        }
    }
    names
}

/// What is wrong with "Works when" in this doc. `read` gives the text of a source file.
fn faults(doc: &str, text: &str, read: impl Fn(&str) -> Option<String>) -> Vec<String> {
    let last = text.lines().rfind(|l| l.starts_with("## "));
    if last != Some(HEADING) {
        return match doc {
            NO_SECTION_YET => vec![],
            _ => vec![format!("{doc} does not end with \"Works when\"")],
        };
    }
    let (_, section) = text.rsplit_once(HEADING).unwrap();
    let is_name = |word: &str| {
        let plain = |c: char| c == '_' || c.is_ascii_lowercase() || c.is_ascii_digit();
        word.contains('_') && word.chars().all(plain)
    };
    let mut faults = vec![];
    let mut found = 0;
    for paragraph in section.split("\n\n") {
        let mut file = FILE;
        // What stands between two backticks is every second part.
        for word in paragraph.split('`').skip(1).step_by(2) {
            if word.ends_with(".rs") {
                file = word;
            } else if is_name(word) {
                let source = read(file).unwrap_or_default();
                match tests(&source).contains(word) {
                    true => found += 1,
                    false => faults.push(format!("{doc} names {word}, which is no test in {file}")),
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
        "a.md names it_walks, which is no test in tests/integration.rs"
    );
    assert_eq!(
        check("a.md", &good.replace("it_runs", "a_helper")),
        "a.md names a_helper, which is no test in tests/integration.rs"
    );
    // The file counts up to the end of the paragraph.
    assert_eq!(
        check("a.md", &format!("{good}\nMore: `it_adds`.\n")),
        "a.md names it_adds, which is no test in tests/integration.rs"
    );
    let gone = good.replace("src/a.rs", "src/b.rs");
    assert_eq!(
        check("a.md", &gone),
        "a.md names it_adds, which is no test in src/b.rs"
    );
    assert_eq!(
        check("a.md", "# a\n\n## Works when\n\nOne day.\n"),
        "\"Works when\" in a.md names no test"
    );
    let missing = "a.md does not end with \"Works when\"";
    assert_eq!(check("a.md", "# a\n"), missing);
    assert_eq!(check("a.md", &format!("{good}\n## More\n")), missing);
    assert_eq!(check("daemon.md", "# a\n"), "");
}
