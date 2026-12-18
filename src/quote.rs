//! Shell quoting. pueue runs the command line through a shell, so every argument must be quoted.

/// Quote one argument so a POSIX shell passes it through unchanged.
pub fn quote(arg: &str) -> String {
    let safe = !arg.is_empty()
        && arg
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "_@%+=:,./-".contains(c));
    if safe {
        arg.to_string()
    } else {
        format!("'{}'", arg.replace('\'', r"'\''"))
    }
}

/// Join arguments into one shell command line.
pub fn join(args: &[String]) -> String {
    args.iter().map(|a| quote(a)).collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_words_stay_bare() {
        assert_eq!(quote("cargo"), "cargo");
        assert_eq!(quote("--test=sim"), "--test=sim");
        assert_eq!(quote("a/b-c_d.rs"), "a/b-c_d.rs");
    }

    #[test]
    fn spaces_and_specials_are_quoted() {
        assert_eq!(quote("a b"), "'a b'");
        assert_eq!(quote("$HOME"), "'$HOME'");
        assert_eq!(quote("a;b&&c"), "'a;b&&c'");
        assert_eq!(quote(""), "''");
    }

    #[test]
    fn single_quotes_are_escaped() {
        assert_eq!(quote("it's"), r"'it'\''s'");
        assert_eq!(quote("say \"hi\""), "'say \"hi\"'");
    }

    #[test]
    fn join_quotes_each_argument() {
        let args = vec!["echo".to_string(), "a b".to_string(), "c'd".to_string()];
        assert_eq!(join(&args), r"echo 'a b' 'c'\''d'");
    }
}
