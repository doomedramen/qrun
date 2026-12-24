//! The end of a job's output, as `run` and `wait` print it (docs/features/run.md, "Output"). A log can
//! be larger than the memory, and so can one line of it, so it is read in pieces.
use std::fmt::{self, Display};
use std::io::{self, BufRead, BufReader, Read, Seek};

/// How many characters of a line are printed.
const LINE: usize = 500;
/// How many lines are printed when the caller names no number.
const LINES: usize = 60;
/// How many characters all of a report may have when the caller names no number of lines.
const REPORT: usize = 25_000;
/// More characters than a header has, without the path in it.
const HEADER: usize = 60;
/// How much of a log is held at once, in bytes.
pub const PIECE: usize = 64 * 1024;

/// A line without its end. Of one that was overwritten with `\r`, the last text.
#[derive(Default)]
pub struct Line {
    /// The first `LINE` characters.
    start: String,
    /// How many characters it has.
    chars: usize,
    /// It ended in `\r`, so what comes now is written over it.
    over: bool,
}

impl Line {
    fn add(&mut self, bytes: &[u8]) {
        for (i, text) in bytes.split(|b| *b == b'\r').enumerate() {
            self.over |= i > 0;
            if text.is_empty() {
                continue;
            }
            if self.over {
                *self = Line::default();
            }
            for part in text.utf8_chunks() {
                self.add_text(part.valid());
                if !part.invalid().is_empty() {
                    self.add_text("\u{fffd}");
                }
            }
        }
    }

    fn add_text(&mut self, text: &str) {
        let room = LINE.saturating_sub(self.chars);
        let count = text.chars().count();
        if count <= room {
            self.start.push_str(text);
        } else {
            self.start.extend(text.chars().take(room));
        }
        self.chars += count;
    }

    fn is_cut(&self) -> bool {
        self.chars > LINE
    }
}

impl Display for Line {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(&self.start)?;
        if self.is_cut() {
            write!(f, " [{} more characters]", self.chars - LINE)?;
        }
        Ok(())
    }
}

/// The lines of a log after the first `skip`.
pub struct Lines<R> {
    from: BufReader<R>,
    /// What has been read and is not in a line yet.
    piece: Vec<u8>,
}

impl<R: Read + Seek> Lines<R> {
    pub fn after(skip: usize, mut log: R) -> io::Result<Lines<R>> {
        log.rewind()?;
        let mut from = BufReader::with_capacity(PIECE, log);
        for _ in 0..skip {
            from.skip_until(b'\n')?;
        }
        let piece = vec![];
        Ok(Lines { from, piece })
    }
}

impl<R: Read> Iterator for Lines<R> {
    type Item = io::Result<Line>;

    fn next(&mut self) -> Option<io::Result<Line>> {
        let mut line = Line::default();
        let mut begun = false;
        loop {
            let mut from = self.from.by_ref().take(PIECE as u64);
            let read = match from.read_until(b'\n', &mut self.piece) {
                Ok(n) => n,
                Err(e) => return Some(Err(e)),
            };
            begun |= read > 0;
            let ended = read == 0 || self.piece.pop_if(|b| *b == b'\n').is_some();
            let rest = if ended { 0 } else { begun_char(&self.piece) };
            let whole = self.piece.len() - rest;
            line.add(&self.piece[..whole]);
            self.piece.drain(..whole);
            if ended {
                return begun.then_some(Ok(line));
            }
        }
    }
}

/// How many bytes at the end are the start of a character whose other bytes are still to come.
fn begun_char(bytes: &[u8]) -> usize {
    let begun = |n: &usize| {
        let end = &bytes[bytes.len() - n..];
        std::str::from_utf8(end).is_err_and(|e| e.valid_up_to() == 0 && e.error_len().is_none())
    };
    (1..=bytes.len().min(3)).find(begun).unwrap_or(0)
}

/// Which lines of a log are printed: the last `shown` of `total`.
#[derive(Debug, Default, PartialEq)]
pub struct Tail {
    pub total: usize,
    pub shown: usize,
    /// One of the last lines is longer than what is printed of it.
    cut: bool,
}

impl Tail {
    /// The last `lines` lines, or as many as a report has by default. `around` is how many characters
    /// the report has besides them and the words of the header.
    pub fn of(
        log: &mut (impl Read + Seek),
        lines: Option<usize>,
        around: usize,
    ) -> io::Result<Tail> {
        log.rewind()?;
        let mut all = BufReader::with_capacity(PIECE, &mut *log);
        let mut total = 0;
        while all.skip_until(b'\n')? > 0 {
            total += 1;
        }
        let mut tail = Tail {
            total,
            shown: total.min(lines.unwrap_or(LINES)),
            cut: false,
        };
        let mut sizes = vec![];
        for line in Lines::after(total - tail.shown, log)? {
            let line = line?;
            tail.cut |= line.is_cut();
            if lines.is_none() {
                sizes.push(line.to_string().chars().count() + 1);
            }
        }
        if lines.is_none() {
            let mut room = REPORT.saturating_sub(around + HEADER);
            let fits = |size: &&usize| match room.checked_sub(**size) {
                Some(rest) => {
                    room = rest;
                    true
                }
                None => false,
            };
            tail.shown = sizes.iter().rev().take_while(fits).count();
        }
        Ok(tail)
    }

    /// The line above the output. `log` names the full log.
    pub fn header(&self, log: &str) -> String {
        let Tail { total, shown, cut } = self;
        let s = if *total == 1 { "" } else { "s" };
        match (total, cut) {
            (0, _) => "qrun: no output\n".into(),
            _ if shown < total => format!("qrun: last {shown} of {total} lines, full {log}\n"),
            (_, true) => format!("qrun: {total} line{s}, long lines cut, full {log}\n"),
            (_, false) => format!("qrun: {total} line{s}\n"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    /// The header and the lines, as a report prints them.
    fn printed(log: impl AsRef<[u8]>, lines: Option<usize>) -> (String, Vec<String>) {
        let mut log = Cursor::new(log.as_ref());
        let tail = Tail::of(&mut log, lines, 0).unwrap();
        let shown = Lines::after(tail.total - tail.shown, &mut log).unwrap();
        let shown: Vec<_> = shown.map(|l| l.unwrap().to_string()).collect();
        assert_eq!(shown.len(), tail.shown);
        (tail.header("PATH"), shown)
    }

    fn line(log: impl AsRef<[u8]>) -> String {
        let (_, mut lines) = printed(log, Some(1));
        lines.pop().unwrap()
    }

    #[test]
    fn the_last_lines_are_shown() {
        let log = "1\n2\n\n4\n5";
        let (header, lines) = printed(log, Some(3));
        assert_eq!(header, "qrun: last 3 of 5 lines, full PATH\n");
        assert_eq!(lines, ["", "4", "5"]);
        for tail in [None, Some(5), Some(usize::MAX)] {
            let (header, lines) = printed(log, tail);
            assert_eq!(header, "qrun: 5 lines\n");
            assert_eq!(lines, ["1", "2", "", "4", "5"]);
        }
        let none = (String::from("qrun: last 0 of 5 lines, full PATH\n"), vec![]);
        assert_eq!(printed(log, Some(0)), none);
        assert_eq!(printed("", None), ("qrun: no output\n".into(), vec![]));
        assert_eq!(
            printed("\n", None),
            ("qrun: 1 line\n".into(), vec!["".into()])
        );
    }

    #[test]
    fn a_long_line_is_cut_at_a_character() {
        let whole = "é".repeat(LINE);
        assert_eq!(line(&whole), whole);
        assert_eq!(
            line(format!("{whole}é€")),
            format!("{whole} [2 more characters]")
        );
        let (header, _) = printed(format!("a\n{whole}b\n"), None);
        assert_eq!(header, "qrun: 2 lines, long lines cut, full PATH\n");
        let (header, _) = printed(format!("{whole}b\na\n"), Some(1));
        assert_eq!(header, "qrun: last 1 of 2 lines, full PATH\n");
    }

    /// Wherever a piece ends, no character is lost, split or counted twice.
    #[test]
    fn a_line_can_be_longer_than_a_piece() {
        for c in ["x", "é", "€", "😀"] {
            for before in 0..4 {
                let count = 2 * PIECE;
                let text = "a".repeat(before) + &c.repeat(count);
                let start: String = text.chars().take(LINE).collect();
                let more = before + count - LINE;
                assert_eq!(line(text), format!("{start} [{more} more characters]"));

                // The same place, where the characters are printed.
                let text = "a".repeat(PIECE - 5 + before) + "\r" + &c.repeat(9) + "\nend";
                let (_, lines) = printed(text, None);
                assert_eq!(lines, [c.repeat(9), "end".into()]);
            }
        }
    }

    #[test]
    fn only_the_last_text_of_an_overwritten_line_counts() {
        for (log, text) in [
            ("1%\r50%\r100%\n", "100%"),
            ("\r1%\r100%", "100%"),
            ("1%\r100%\r", "100%"),
            ("1%\r100%\r\n", "100%"),
            ("whole\r\n", "whole"),
            ("whole\r\r\n", "whole"),
            ("\r\n", ""),
        ] {
            assert_eq!(line(log), text, "{log:?}");
        }
        let long = "x".repeat(LINE + 1);
        assert_eq!(line(format!("{long}\rdone\n")), "done");
        let (header, _) = printed(format!("{long}\rdone\n"), None);
        assert_eq!(header, "qrun: 1 line\n");
    }

    #[test]
    fn what_is_not_utf8_is_replaced_as_the_standard_library_does() {
        for log in [
            &b"a\xffb"[..],
            b"\xe2\x82",
            b"\xf0\x9f\x98x\xe2",
            b"\x80\x80\xc3",
        ] {
            assert_eq!(line(log), String::from_utf8_lossy(log));
            let moved = [&b"x\r".repeat(PIECE / 2 - 1), log].concat();
            assert_eq!(line(moved), String::from_utf8_lossy(log));
        }
    }

    #[test]
    fn a_report_has_a_limit_unless_the_caller_names_a_number_of_lines() {
        let log = format!("{}\n", "é".repeat(LINE + 1)).repeat(LINES);
        let size = LINE + " [1 more characters]\n".len();
        for around in [0, 300, 2 * REPORT] {
            let tail = Tail::of(&mut Cursor::new(&log), None, around).unwrap();
            let room = REPORT.saturating_sub(around + HEADER);
            assert_eq!((tail.total, tail.shown), (LINES, room / size));
        }
        assert_eq!(printed(&log, Some(LINES)).1.len(), LINES);

        let most = usize::MAX;
        for (shown, cut) in [(most, true), (LINES, false)] {
            let total = most;
            let header = Tail { total, shown, cut }.header("");
            assert!(header.len() < HEADER, "{header}");
        }
    }
}
