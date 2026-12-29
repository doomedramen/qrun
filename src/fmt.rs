//! Durations, and texts that have to fit on a line.
use unicode_width::UnicodeWidthChar;

/// Format seconds as `4.2s`, `12s`, `3m12s` or `1h02m05s`.
pub fn duration(secs: f64) -> String {
    let secs = secs.max(0.0);
    if secs < 9.95 {
        return format!("{secs:.1}s");
    }
    let r = secs.round() as u64;
    if r < 60 {
        format!("{r}s")
    } else if r < 3600 {
        format!("{}m{:02}s", r / 60, r % 60)
    } else {
        format!("{}h{:02}m{:02}s", r / 3600, (r % 3600) / 60, r % 60)
    }
}

/// Put a text of several lines on one line.
pub fn one_line(text: &str) -> String {
    let parts: Vec<&str> = text
        .split(['\n', '\r'])
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .collect();
    parts.join(", ")
}

/// A text with each control character as a space. A line break is one, and so is the start of each code for the
/// terminal, which could hide or change what stands around the text.
pub fn plain(text: &str) -> String {
    text.replace(char::is_control, " ")
}

/// A text as it is shown in a list: `plain`, and cut to `max` characters.
pub fn cell(text: &str, max: usize) -> String {
    truncate(&plain(text), max)
}

/// Cut `s` to at most `max` characters, ending with an ellipsis when cut.
pub fn truncate(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        let mut out: String = s.chars().take(max.saturating_sub(1)).collect();
        out.push('…');
        out
    }
}

/// How many columns of a terminal a character takes: two, or none if it changes the one before.
fn width(c: char) -> usize {
    c.width().unwrap_or(1)
}

/// How many columns of a terminal a text takes on one line.
pub fn columns(text: &str) -> usize {
    text.chars().map(width).sum()
}

/// A text on one line, as `cell` makes it, in exactly so many columns of a terminal: filled up with spaces, or
/// without its end, and an ellipsis there.
pub fn cell_start(text: &str, most: usize) -> String {
    let mut text = plain(text);
    if columns(&text) > most {
        let mut used = 1;
        text = text
            .chars()
            .take_while(|c| {
                used += width(*c);
                used <= most
            })
            .collect();
        text.push('…');
    }
    let free = most.saturating_sub(columns(&text));
    text + &" ".repeat(free)
}

/// As `cell_start`, but without its start if it is too long.
pub fn cell_end(text: &str, most: usize) -> String {
    let text = plain(text);
    let whole = columns(&text);
    if whole <= most {
        return text + &" ".repeat(most - whole);
    }
    let mut used = 1;
    let (mut from, mut taken) = (text.len(), used);
    for (at, c) in text.char_indices().rev() {
        used += width(c);
        if used > most {
            break;
        }
        // What changes a character that is cut off goes with it.
        if width(c) > 0 {
            (from, taken) = (at, used);
        }
    }
    let end = &text[from..];
    format!("…{end}{}", " ".repeat(most.saturating_sub(taken)))
}

/// A folder and the path below it. Either can be empty.
pub fn path(folder: &str, below: &str) -> String {
    let slash = if folder.is_empty() || below.is_empty() {
        ""
    } else {
        "/"
    };
    format!("{folder}{slash}{below}")
}

/// A `path` as `cell_end` makes it. The path below the folder gives way first. If the folder has others before it,
/// they are what tells it from one of the same name, so the first of them gives way last.
pub fn cell_path(folder: &str, below: &str, most: usize) -> String {
    let whole = path(folder, below);
    let first = folder.split_once('/').map(|(first, _)| first);
    let kept = match first {
        _ if !below.is_empty() && columns(folder) + 1 < most => folder,
        Some(first) => first,
        None if below.is_empty() => "",
        None => folder,
    };
    if kept.is_empty() {
        return cell_end(&whole, most);
    }
    match most.saturating_sub(columns(kept) + 1) {
        0 => cell_end(&format!("{kept}/…"), most),
        left => {
            let rest = cell_end(&whole[kept.len() + 1..], left);
            cell_end(&format!("{kept}/{rest}"), most)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_duration_has_at_most_three_parts() {
        assert_eq!(duration(0.34), "0.3s");
        assert_eq!(duration(4.2), "4.2s");
        assert_eq!(duration(12.4), "12s");
        assert_eq!(duration(59.6), "1m00s");
        assert_eq!(duration(192.0), "3m12s");
        assert_eq!(duration(245.0), "4m05s");
        assert_eq!(duration(3725.0), "1h02m05s");
        assert_eq!(duration(-1.0), "0.0s");
    }

    #[test]
    fn a_cut_text_ends_with_an_ellipsis() {
        assert_eq!(truncate("abc", 5), "abc");
        assert_eq!(truncate("abcdef", 4), "abc…");
    }

    #[test]
    fn a_control_character_is_a_space_in_every_text_of_a_list() {
        // The last three: DEL, and two that begin a code in one character.
        for c in [
            '\n', '\r', '\t', '\0', '\u{7}', '\u{1b}', '\u{7f}', '\u{90}', '\u{9b}',
        ] {
            let text = format!("a{c}bc");
            assert_eq!(plain(&text), "a bc", "{c:?}");
            assert_eq!(cell(&text, 3), "a …", "{c:?}");
            assert_eq!(cell_start(&text, 3), "a …", "{c:?}");
            assert_eq!(cell_start(&text, 5), "a bc ", "{c:?}");
            assert_eq!(cell_end(&format!("/{text}"), 4), "… bc", "{c:?}");
            assert_eq!(cell_path(&text, &text, 9), "a bc/a bc", "{c:?}");
        }
    }

    #[test]
    fn a_directory_loses_its_start_and_fills_its_columns() {
        assert_eq!(cell_end("/a/bc", 7), "/a/bc  ");
        assert_eq!(cell_end("/a/bcde", 7), "/a/bcde");
        assert_eq!(cell_end("/a/bcdef", 7), "…/bcdef");
        assert_eq!(cell_end("/a\nb", 5), "/a b ");
        // Two columns each. The second one here would need one more than there is.
        assert_eq!(cell_end("/日本", 5), "/日本");
        assert_eq!(cell_end("/日本", 4), "…本 ");
        assert_eq!(cell_end("/日本", 6), "/日本 ");
        // An accent of its own takes no column, and does not go to the ellipsis when its letter is cut off.
        assert_eq!(cell_end("cafe\u{301}", 5), "cafe\u{301} ");
        assert_eq!(cell_end("/cafe\u{301}s", 3), "…e\u{301}s");
        assert_eq!(cell_end("/cafe\u{301}s", 2), "…s");
    }
    #[test]
    fn a_name_loses_its_end_and_fills_its_columns() {
        assert_eq!(cell_start("abc", 5), "abc  ");
        assert_eq!(cell_start("abcde", 5), "abcde");
        assert_eq!(cell_start("abcdef", 5), "abcd…");
        assert_eq!(cell_start("a\nb", 3), "a b");
        assert_eq!(cell_start("日本", 4), "日本");
        assert_eq!(cell_start("日本語", 5), "日本…");
        assert_eq!(cell_start("日本語", 4), "日… ");
    }

    #[test]
    fn a_path_below_a_folder_gives_way_before_the_folder() {
        let cell = |most| cell_path("fix-login", "crates/core", most);
        assert_eq!(cell(22), "fix-login/crates/core ");
        assert_eq!(cell(21), "fix-login/crates/core");
        assert_eq!(cell(15), "fix-login/…core");
        assert_eq!(cell(11), "fix-login/…");
        assert_eq!(cell(10), "…x-login/…");
        assert_eq!(cell_path("fix-login", "", 10), "fix-login ");
        assert_eq!(cell_path("fix-login", "", 6), "…login");
        assert_eq!(cell_path(".", "crates/core", 8), "./…/core");
        assert_eq!(cell_path("", "~/a/directory", 10), "…directory");
    }

    #[test]
    fn a_folder_gives_way_before_the_one_that_tells_it_from_another() {
        let cell = |most| cell_path("feature/login", "src/api", most);
        assert_eq!(cell(21), "feature/login/src/api");
        assert_eq!(cell(20), "feature/login/…c/api");
        assert_eq!(cell(15), "feature/login/…");
        assert_eq!(cell(14), "feature/…c/api");
        assert_eq!(cell(9), "feature/…");
        assert_eq!(cell(8), "…ature/…");
        assert_eq!(cell_path("feature/login", "", 14), "feature/login ");
        assert_eq!(cell_path("feature/login", "", 10), "feature/…n");
        assert_eq!(cell_path("bugfix/login", "", 10), "bugfix/…in");
        assert_eq!(cell_path("/login", "", 5), "…ogin");
    }
}
