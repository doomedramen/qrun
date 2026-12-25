//! Durations, and texts that have to fit on a line.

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
}
