//! Durations, and texts that have to fit on a line.
use unicode_width::UnicodeWidthChar;

/// How many characters of a command, or of the name of a group, are shown.
pub const COMMAND_WIDTH: usize = 60;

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

/// A `path` in exactly so many columns, at least 8. What does not tell two worktrees apart gives way first: the
/// path below the folder, then the last part of a folder that has others before it, because another worktree has
/// the same one. What is left loses its middle if it is still too long.
pub fn cell_path(folder: &str, below: &str, most: usize) -> String {
    let whole = path(folder, below);
    if folder.is_empty() || columns(&whole) <= most {
        return cell_end(&whole, most);
    }
    let before = folder.rsplit_once('/').map_or("", |(before, _)| before);
    let kept = if !below.is_empty() && (before.is_empty() || columns(folder) + 2 <= most) {
        folder
    } else {
        before
    };
    let text = if kept.is_empty() {
        without_middle(folder, most)
    } else if columns(kept) + 2 > most {
        without_middle(kept, most - 2) + "/…"
    } else {
        let rest = &whole[kept.len() + 1..];
        match most - columns(kept) - 1 {
            // Two letters or less say nothing.
            left if left < 4 && columns(rest) > left => format!("{kept}/…"),
            left => format!("{kept}/{}", cell_end(rest, left)),
        }
    };
    cell_end(&text, most)
}

/// A name of more than `most` columns without its middle: names often differ at one of their ends. A date in front
/// says little: it goes first, and as much of its end is shown as there is room for.
fn without_middle(name: &str, most: usize) -> String {
    let undated = without_date(name);
    if undated.len() < name.len() && columns(undated) <= most {
        return cell_end(name, most).trim_end().to_string();
    }
    let name = undated;
    let mut used = 0;
    let end_of_start = name.char_indices().find(|(_, c)| {
        used += width(*c);
        used > 3
    });
    let (start, rest) = name.split_at(end_of_start.map_or(name.len(), |(at, _)| at));
    let end = cell_end(rest, most - columns(start));
    format!("{start}{}", end.trim_end())
}

/// `login` of `2026-12-27-login`.
fn without_date(name: &str) -> &str {
    let is_like = |(b, like): (u8, u8)| match like {
        b'0' => b.is_ascii_digit(),
        _ => b == like,
    };
    let date = "0000-00-00-";
    if name.len() > date.len() && name.bytes().zip(date.bytes()).all(is_like) {
        &name[date.len()..]
    } else {
        name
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
        assert_eq!(cell(14), "fix-login/…ore");
        assert_eq!(cell(13), "fix-login/…  ", "not `…re`");
        assert_eq!(cell(11), "fix-login/…");
        assert_eq!(cell(10), "fix…ogin/…");
        assert_eq!(cell_path("fix-login", "a", 11), "fix-login/a");
        assert_eq!(cell_path(".", "crates/core", 8), "./…/core");
        assert_eq!(cell_path("", "~/a/directory", 10), "…directory");
    }

    #[test]
    fn a_folder_with_a_shared_name_gives_way_before_those_that_tell_it_from_another() {
        let cell = |most| cell_path("feature/login", "src/api", most);
        assert_eq!(cell(21), "feature/login/src/api");
        assert_eq!(cell(20), "feature/login/…c/api");
        assert_eq!(cell(15), "feature/login/…");
        assert_eq!(cell(14), "feature/…c/api");
        assert_eq!(cell(10), "feature/… ");
        assert_eq!(cell(8), "fea…re/…");
        assert_eq!(cell_path("feature/login", "", 13), "feature/login");
        assert_eq!(cell_path("feature/login", "", 12), "feature/…gin");
        assert_eq!(cell_path("feature/login", "", 10), "feature/… ");
        // All of them, not only the first.
        for before in ["ann/api", "ann/web", "bob/api", "bob/web"] {
            let cell = |below| cell_path(&format!("{before}/login"), below, 10);
            assert_eq!(cell(""), format!("{before}/… "));
            assert_eq!(cell("src"), format!("{before}/… "));
        }
    }

    #[test]
    fn a_name_that_is_still_too_long_loses_its_middle() {
        let cell = |folder, most| cell_path(folder, "", most);
        assert_eq!(cell("add-payment-page/cart", 16), "add…yment-page/…");
        assert_eq!(cell("fix-payment-page/cart", 16), "fix…yment-page/…");
        assert_eq!(cell("api-service/login", 10), "api…vice/…");
        assert_eq!(cell("web-service/login", 10), "web…vice/…");
        // A name of its own as well.
        assert_eq!(cell("fix-login", 9), "fix-login");
        assert_eq!(cell("fix-login", 8), "fix…ogin");
        assert_eq!(cell("/a-long-login", 10), "/a-…-login");
        // A date goes first.
        assert_eq!(cell("2026-12-29-add-login", 16), "…12-29-add-login");
        assert_eq!(cell("2026-12-29-add-login", 10), "…add-login");
        assert_eq!(cell("2026-12-29-fix-login", 10), "…fix-login");
        assert_eq!(
            cell("2026-12-29-add-a-login", 11),
            "…dd-a-login",
            "cut, and seen to be"
        );
        assert_eq!(cell("2026-12-27-login/shop", 10), "…7-login/…");
        assert_eq!(cell("2026-12-28-add-payment-page", 10), "add…t-page");
        assert_eq!(cell("2026-12-28-", 10), "202…12-28-");
        // Two columns each, and an accent of its own.
        assert_eq!(cell("日本語日本語", 10), "日…日本語 ");
        assert_eq!(cell("日本語日本語/a", 10), "日…本語/… ");
        assert_eq!(cell("cafe\u{301}-of-login", 10), "caf…-login");
        assert_eq!(cell("cae\u{301}-of-the-login", 10), "cae\u{301}…-login");
    }
}
