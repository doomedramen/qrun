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

/// Join arguments into one shell command line. In a `NAME=value` in front of the command only the value is
/// quoted: with the name in quotes too, the shell would take it for the name of a program.
pub fn join(args: &[String]) -> String {
    let before = args.iter().take_while(|a| variable(a).is_some()).count();
    // Without a command after them they stay as they are. Else a whole command line in one argument,
    // `A=1 make`, would only set `A`, and end with exit 0.
    let before = if before < args.len() { before } else { 0 };
    let word = |(i, arg): (usize, &String)| match variable(arg) {
        Some((name, value)) if i < before && !value.is_empty() => {
            format!("{name}={}", quote(value))
        }
        _ => quote(arg),
    };
    args.iter()
        .enumerate()
        .map(word)
        .collect::<Vec<_>>()
        .join(" ")
}

/// The name and the value, if a shell can take this argument for a variable.
fn variable(arg: &str) -> Option<(&str, &str)> {
    let (name, value) = arg.split_once('=')?;
    let valid = !name.is_empty()
        && !name.starts_with(|c: char| c.is_ascii_digit())
        && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
    valid.then_some((name, value))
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

    fn joined(args: &[&str]) -> String {
        join(&args.iter().map(|a| a.to_string()).collect::<Vec<_>>())
    }

    #[test]
    fn only_the_value_of_a_variable_before_the_command_is_quoted() {
        assert_eq!(
            joined(&["A=x y", "_b2=$(p)", "C=it's", "D=", "E=1", "cmd"]),
            r"A='x y' _b2='$(p)' C='it'\''s' D= E=1 cmd"
        );
        assert_eq!(
            joined(&["A=~/x:~", "B=c=d e", "cmd"]),
            "A='~/x:~' B='c=d e' cmd"
        );
        assert_eq!(joined(&["cmd", "A=x y"]), "cmd 'A=x y'");
        assert_eq!(joined(&["A=1", "cmd", "B=x y"]), "A=1 cmd 'B=x y'");
    }

    #[test]
    fn what_is_no_variable_is_quoted_as_a_whole() {
        for arg in ["2A=x y", "=x y", "A-B=x y", "é=x y", "./A=x y", "A B=x"] {
            assert_eq!(
                joined(&[arg, "B=x y", "cmd"]),
                format!("'{arg}' 'B=x y' cmd")
            );
        }
        assert_eq!(joined(&["A=1 make"]), "'A=1 make'");
        assert_eq!(joined(&["A=1", "B=x y"]), "A=1 'B=x y'");
    }
}
