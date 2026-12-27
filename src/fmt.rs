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

/// A text as it is shown in a list: on one line, each line break as a space, and cut to `max` characters.
pub fn cell(text: &str, max: usize) -> String {
    truncate(&text.replace(['\n', '\r'], " "), max)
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

/// A text on one line, as `cell` makes it, in exactly so many columns of a terminal: filled up with spaces, or
/// without its start, and an ellipsis there. A character can take two columns, or none if it changes the one before.
pub fn cell_end(text: &str, columns: usize) -> String {
    let width = |c: char| c.width().unwrap_or(1);
    let text = text.replace(['\n', '\r'], " ");
    let whole: usize = text.chars().map(width).sum();
    if whole <= columns {
        return text + &" ".repeat(columns - whole);
    }
    let mut used = 1;
    let (mut from, mut taken) = (text.len(), used);
    for (at, c) in text.char_indices().rev() {
        used += width(c);
        if used > columns {
            break;
        }
        // What changes a character that is cut off goes with it.
        if width(c) > 0 {
            (from, taken) = (at, used);
        }
    }
    let end = &text[from..];
    format!("…{end}{}", " ".repeat(columns.saturating_sub(taken)))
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
}
