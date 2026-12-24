//! The end of a job's output, as `run` and `wait` print it (docs/features/run.md, "Output"). A log can
//! be larger than the memory, and so can one line of it, so it is read in pieces.
use std::fmt::{self, Display};
use std::io::{self, BufRead, BufReader, Read, Seek};

/// How many characters of a line are printed.
const LINE: usize = 500;
/// How many of them are from the start of a line that is cut, and how many from its end.
const HALF: usize = LINE / 2;
/// How many lines are printed when the caller names no number.
const LINES: usize = 60;
/// The size that a report may have when the caller names no number of lines, as `size` counts it.
const REPORT: usize = 25_000;
/// More characters than a header has, without the path in it.
const HEADER: usize = 60;
/// How much of a log is held at once, in bytes.
pub const PIECE: usize = 64 * 1024;

/// The size of a text in UTF-16 units. There are never fewer of them than characters, so a limit on
/// them holds for a harness that counts either.
pub fn size(text: &str) -> usize {
    text.encode_utf16().count()
}

/// Where in a colour code, or another code for the terminal, a line is.
#[derive(Clone, Copy, Default, PartialEq)]
enum Code {
    #[default]
    None,
    /// After `ESC`.
    Begun,
    /// After `ESC (` or `ESC )`, which choose a character set.
    Charset,
    /// After `ESC [`, up to a letter.
    Control,
}

impl Code {
    /// Whether `c` is text. A code that is not well-formed ends at once, so that it hides nothing.
    fn is_text(&mut self, c: char) -> bool {
        let (next, text) = match (*self, c) {
            (_, '\x1b') => (Code::Begun, false),
            (Code::Begun, '[') => (Code::Control, false),
            (Code::Begun, '(' | ')') => (Code::Charset, false),
            (Code::Charset, '0'..='9' | 'A'..='Z') => (Code::None, false),
            (Code::Control, '0'..='?') => (Code::Control, false),
            (Code::Control, '@'..='~') => (Code::None, false),
            _ => (Code::None, true),
        };
        *self = next;
        text
    }
}

/// A line without its line break. Of one that was overwritten with `\r`, the last text.
#[derive(Default)]
pub struct Line {
    /// The first `LINE` characters, as they are.
    whole: String,
    /// How many characters it has.
    chars: usize,
    /// Without the codes for the terminal: the first `HALF` characters, the last `HALF` of the others,
    /// and how many there are in all.
    start: String,
    end: String,
    text: usize,
    code: Code,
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
            self.add_text(&String::from_utf8_lossy(text));
        }
    }

    fn add_text(&mut self, text: &str) {
        let room = LINE.saturating_sub(self.chars);
        self.whole.extend(text.chars().take(room));
        self.chars += text.chars().count();

        let text: String = text.chars().filter(|c| self.code.is_text(*c)).collect();
        let mut rest = text.chars();
        let room = HALF.saturating_sub(self.text);
        self.start.extend(rest.by_ref().take(room));
        self.end.push_str(rest.as_str());
        let extra = self.end.chars().count().saturating_sub(HALF);
        let from = self.end.char_indices().nth(extra).map_or(0, |(i, _)| i);
        self.end.drain(..from);
        self.text += text.chars().count();
    }

    /// Text is missing in what is printed.
    fn is_cut(&self) -> bool {
        self.text > LINE
    }
}

impl Display for Line {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let Line { start, end, .. } = self;
        if self.chars <= LINE {
            f.write_str(&self.whole)
        } else if self.is_cut() {
            // Without codes: one that is cut off, or not taken back, would change what comes after it.
            write!(f, "{start} [{} more characters] {end}", self.text - LINE)
        } else {
            write!(f, "{start}{end}")
        }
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
    /// The last `lines` lines, or as many as a report has by default. `around` is the size of what the
    /// report has besides them and the words of the header.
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
                sizes.push(size(&line.to_string()) + 1);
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
        let half = "é".repeat(HALF);
        assert_eq!(
            line(format!("{whole}😀€")),
            format!("{half} [2 more characters] {}😀€", "é".repeat(HALF - 2))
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
                let start: String = text.chars().take(HALF).collect();
                let more = before + count - LINE;
                let cut = format!("{start} [{more} more characters] {}", c.repeat(HALF));
                assert_eq!(line(&text), cut);
                let end = "error: E0425";
                let end = c.repeat(HALF - end.len()) + end;
                assert!(line(text + &end).ends_with(&format!("characters] {end}")));

                // The same place, where the characters are printed.
                let text = "a".repeat(PIECE - 5 + before) + "\r" + &c.repeat(9) + "\nend";
                let (_, lines) = printed(text, None);
                assert_eq!(lines, [c.repeat(9), "end".into()]);
            }
        }
    }

    /// Nor is a code for the terminal cut in two, or left without the one that takes it back.
    #[test]
    fn a_cut_line_has_no_codes_for_the_terminal() {
        let (a, b) = ("a".repeat(LINE), "b".repeat(LINE));
        let cut = format!("{} [500 more characters] {}", &a[..HALF], &b[..HALF]);
        for code in ["\x1b[31m", "\x1b[1;38:5:9m", "\x1b[m", "\x1b[K", "\x1b(B"] {
            // At the start, where the start and the end are cut, and last.
            for at in [0, 1, HALF - 1, HALF, HALF + 1, 2 * LINE - HALF, 2 * LINE] {
                let mut text = format!("{a}{b}");
                text.insert_str(at, code);
                assert_eq!(line(&text), cut, "{code:?} at {at}");
            }
            // Where a piece ends.
            for before in 1..=code.len() {
                let text = "a".repeat(PIECE - before) + code + &b;
                assert!(line(text).ends_with(&format!(
                    "[{} more characters] {}",
                    PIECE - before,
                    &b[..HALF]
                )));
            }
            // All of the text fits, so nothing is missing, and a short line stays as it is.
            let (header, lines) = printed(code.repeat(LINE) + "text", None);
            assert_eq!((header.as_str(), &*lines[0]), ("qrun: 1 line\n", "text"));
            assert_eq!(line(format!("{code}text")), format!("{code}text"));
        }
        // What only looks like a code hides nothing.
        for (code, text) in [
            ("\x1b[31 error", " error"),
            ("\x1b]error", "]error"),
            ("\x1b[31\x1b[merror", "error"),
            ("\x1b(é", "é"),
            ("\x1b", ""),
        ] {
            let text = format!(" {}{text}", &b[text.chars().count()..HALF]);
            assert!(line(format!("{a}{b}{code}")).ends_with(&text), "{code:?}");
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
        let size = LINE + " [1 more characters] \n".len();
        for around in [0, 300, 2 * REPORT] {
            let tail = Tail::of(&mut Cursor::new(&log), None, around).unwrap();
            let room = REPORT.saturating_sub(around + HEADER);
            assert_eq!((tail.total, tail.shown), (LINES, room / size));
        }
        assert_eq!(printed(&log, Some(LINES)).1.len(), LINES);

        // Each of these characters is two UTF-16 units.
        let (_, lines) = printed(log.replace('é', "😀"), None);
        let sizes: usize = lines.iter().map(|l| super::size(l) + 1).sum();
        assert!(
            (REPORT - 1200..=REPORT - HEADER).contains(&sizes),
            "{sizes}"
        );

        let most = usize::MAX;
        for (shown, cut) in [(most, true), (LINES, false)] {
            let total = most;
            let header = Tail { total, shown, cut }.header("");
            assert!(header.len() < HEADER, "{header}");
        }
    }
}
