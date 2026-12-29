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
/// More characters than a header has.
const HEADER: usize = 60;
/// How much of a log is held at once, in bytes.
pub const PIECE: usize = 64 * 1024;

/// The size of a text in UTF-16 units. There are never fewer of them than characters, so a limit on
/// them holds for a harness that counts either.
pub fn size(text: &str) -> usize {
    text.encode_utf16().count()
}

/// Takes back what a code for the terminal has set: colours and the like, and the character set. The same
/// as `tput sgr0` prints.
const RESET: &str = "\x1b(B\x0f\x1b[0m";

/// Whether a character can change how the terminal shows what comes after it. In a cut line it is left out.
/// U+0080 to U+009F are codes too: U+009B means `ESC [`. `\x0e` and `\x0f` switch the character set.
fn is_control(c: char) -> bool {
    matches!(c, '\x1b' | '\x0e' | '\x0f' | '\u{80}'..='\u{9f}')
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
    /// After `ESC [` or U+009B, up to a letter. `erases` as long as nothing but `0` and `2` has come:
    /// a `K` or `J` now erases the line, if the cursor is at its start.
    Control { erases: bool },
}

impl Code {
    /// Whether `c` is text. A code that is not well-formed ends at once, so that it hides nothing.
    fn is_text(&mut self, c: char) -> bool {
        let (next, text) = match (*self, c) {
            (_, '\x1b') => (Code::Begun, false),
            (_, '\u{9b}') => (Code::Control { erases: true }, false),
            (_, c) if is_control(c) => (Code::None, false),
            (Code::Begun, '[') => (Code::Control { erases: true }, false),
            (Code::Begun, '(' | ')') => (Code::Charset, false),
            (Code::Charset, '0'..='9' | 'A'..='Z') => (Code::None, false),
            (Code::Control { erases }, '0'..='?') => {
                let erases = erases && matches!(c, '0' | '2');
                (Code::Control { erases }, false)
            }
            (Code::Control { .. }, '@'..='~') => (Code::None, false),
            _ => (Code::None, true),
        };
        *self = next;
        text
    }

    /// Whether `c` ends a code that erases a line from its start.
    fn is_erased_by(self, c: char) -> bool {
        self == Code::Control { erases: true } && matches!(c, 'K' | 'J')
    }
}

/// A line without its line break. Of one that was overwritten with `\r`, the last text. Codes alone
/// overwrite nothing, unless one of them erases the line.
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
    /// It ended in `\r`, so the text that comes now is written over it.
    over: bool,
    /// The codes that have come since, the first `LINE` characters, and how many there are in all.
    held: String,
    held_chars: usize,
    /// Its codes are left out, and one of them may have taken back what a line before it has set.
    reset: bool,
    /// Text with codes was overwritten.
    lost: bool,
    /// The same as `reset`, for the overwritten codes. They came before this text, and its own still count.
    reset_before: bool,
}

impl Line {
    fn add(&mut self, bytes: &[u8]) {
        for (i, text) in bytes.split(|b| *b == b'\r').enumerate() {
            if i > 0 && !self.over {
                self.over = true;
                self.code = Code::None;
            }
            let text = String::from_utf8_lossy(text);
            let rest = if self.over { self.hold(&text) } else { &text };
            if !rest.is_empty() {
                self.add_text(rest);
            }
        }
    }

    /// Holds the codes at the start of `text`. What comes after them begins the line anew, and is returned.
    fn hold<'a>(&mut self, text: &'a str) -> &'a str {
        for (i, c) in text.char_indices() {
            let before = self.code;
            if self.code.is_text(c) || before.is_erased_by(c) {
                *self = Line {
                    lost: self.lost || self.has_codes(),
                    code: before,
                    whole: std::mem::take(&mut self.held),
                    chars: self.held_chars,
                    ..Line::default()
                };
                return &text[i..];
            }
            if self.held_chars < LINE {
                self.held.push(c);
            }
            self.held_chars += 1;
        }
        ""
    }

    /// Nothing more comes. The codes that are held have overwritten nothing, so they belong to the text.
    fn end(&mut self) {
        let room = LINE.saturating_sub(self.chars);
        self.whole.extend(self.held.chars().take(room));
        self.chars += self.held_chars;
    }

    fn has_codes(&self) -> bool {
        self.chars > self.text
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
        f.write_str(if self.reset_before { RESET } else { "" })?;
        if self.chars <= LINE {
            f.write_str(&self.whole)
        } else if self.is_cut() {
            // Without codes: one that is cut off, or not taken back, would change what comes after it.
            write!(f, "{start} [{} more characters] {end}", self.text - LINE)
        } else {
            write!(f, "{start}{end}")
        }?;
        f.write_str(if self.reset { RESET } else { "" })
    }
}

/// The lines of a log after the first `skip`.
pub struct Lines<R> {
    from: BufReader<R>,
    /// What has been read and is not in a line yet.
    piece: Vec<u8>,
    /// NUL bytes are left out.
    no_nuls: bool,
    /// A line had codes that are printed, and none after it had to be reset.
    codes: bool,
}

impl<R: Read + Seek> Lines<R> {
    fn after(skip: usize, no_nuls: bool, mut log: R) -> io::Result<Lines<R>> {
        log.rewind()?;
        let mut from = BufReader::with_capacity(PIECE, log);
        for _ in 0..skip {
            from.skip_until(b'\n')?;
        }
        Ok(Lines {
            from,
            piece: vec![],
            no_nuls,
            codes: false,
        })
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
            if self.no_nuls {
                self.piece.retain(|b| *b != 0);
            }
            let rest = if ended { 0 } else { begun_char(&self.piece) };
            let whole = self.piece.len() - rest;
            line.add(&self.piece[..whole]);
            self.piece.drain(..whole);
            if ended {
                line.end();
                if line.lost {
                    line.reset_before = std::mem::take(&mut self.codes);
                }
                if line.chars <= LINE {
                    self.codes |= line.has_codes();
                } else if line.has_codes() {
                    line.reset = std::mem::take(&mut self.codes);
                }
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

/// A log that is read once, with a count of its NUL bytes. On Linux a job can empty its log and write on
/// at the old place, and what lies before that place is then read as NUL bytes.
struct CountNuls<R> {
    log: R,
    count: u64,
    last_is_nul: bool,
    /// Two of them stood side by side. One alone is a separator, as `find -print0` writes it.
    run: bool,
}

impl<R: Read> Read for CountNuls<R> {
    fn read(&mut self, to: &mut [u8]) -> io::Result<usize> {
        let n = self.log.read(to)?;
        let bytes = &to[..n];
        // Most logs have none, and this look is fast.
        if bytes.contains(&0) {
            for b in bytes {
                self.count += u64::from(*b == 0);
                self.run |= *b == 0 && self.last_is_nul;
                self.last_is_nul = *b == 0;
            }
        } else if n > 0 {
            self.last_is_nul = false;
        }
        Ok(n)
    }
}

/// Which lines of a log are printed: the last `shown` of `total`.
#[derive(Debug, Default, PartialEq)]
pub struct Tail {
    pub total: usize,
    pub shown: usize,
    /// One of the last lines is longer than what is printed of it.
    cut: bool,
    /// How many NUL bytes the log has, if some stand side by side. Then none is printed.
    nuls: u64,
}

impl Tail {
    /// The last `lines` lines, or as many as a report has by default. `around` is the size of what the
    /// report has besides them and the header.
    pub fn of(
        log: &mut (impl Read + Seek),
        lines: Option<usize>,
        around: usize,
    ) -> io::Result<Tail> {
        log.rewind()?;
        let counted = CountNuls {
            log: &mut *log,
            count: 0,
            last_is_nul: false,
            run: false,
        };
        let mut all = BufReader::with_capacity(PIECE, counted);
        let mut total = 0;
        while all.skip_until(b'\n')? > 0 {
            total += 1;
        }
        let CountNuls { count, run, .. } = all.into_inner();
        let mut tail = Tail {
            total,
            shown: total.min(lines.unwrap_or(LINES)),
            cut: false,
            nuls: if run { count } else { 0 },
        };
        let mut sizes = vec![];
        for line in tail.lines(log)? {
            let line = line?;
            tail.cut |= line.is_cut();
            if lines.is_none() {
                sizes.push(size(&line.to_string()) + 1);
            }
        }
        if lines.is_none() {
            let around = around + HEADER + size(&tail.nuls_line());
            let mut room = REPORT.saturating_sub(around);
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

    /// The lines that are printed.
    pub fn lines<R: Read + Seek>(&self, log: R) -> io::Result<Lines<R>> {
        Lines::after(self.total - self.shown, self.nuls > 0, log)
    }

    /// Says that NUL bytes are left out, and on Linux what they can mean. Empty if none are.
    fn nuls_line(&self) -> String {
        let why = if cfg!(target_os = "linux") {
            "; if the job wrote to /dev/stderr or /dev/stdout with > or tee, the output before that is \
             lost (>&2 is safe)"
        } else {
            ""
        };
        match self.nuls {
            0 => String::new(),
            n => format!("qrun: {n} NUL bytes left out{why}\n"),
        }
    }

    /// What stands above the output: one line, and one more if NUL bytes are left out.
    pub fn header(&self) -> String {
        let Tail { total, shown, .. } = self;
        let s = if *total == 1 { "" } else { "s" };
        let header = match (total, self.cut) {
            (0, _) => "qrun: no output\n".into(),
            _ if shown < total => format!("qrun: last {shown} of {total} lines\n"),
            (_, true) => format!("qrun: {total} line{s}, long lines cut\n"),
            (_, false) => format!("qrun: {total} line{s}\n"),
        };
        header + &self.nuls_line()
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
        let shown = tail.lines(&mut log).unwrap();
        let shown: Vec<_> = shown.map(|l| l.unwrap().to_string()).collect();
        assert_eq!(shown.len(), tail.shown);
        (tail.header(), shown)
    }

    fn line(log: impl AsRef<[u8]>) -> String {
        let (_, mut lines) = printed(log, Some(1));
        lines.pop().unwrap()
    }

    #[test]
    fn the_last_lines_are_shown() {
        let log = "1\n2\n\n4\n5";
        let (header, lines) = printed(log, Some(3));
        assert_eq!(header, "qrun: last 3 of 5 lines\n");
        assert_eq!(lines, ["", "4", "5"]);
        for tail in [None, Some(5), Some(usize::MAX)] {
            let (header, lines) = printed(log, tail);
            assert_eq!(header, "qrun: 5 lines\n");
            assert_eq!(lines, ["1", "2", "", "4", "5"]);
        }
        let none = (String::from("qrun: last 0 of 5 lines\n"), vec![]);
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
        assert_eq!(header, "qrun: 2 lines, long lines cut\n");
        let (header, _) = printed(format!("{whole}b\na\n"), Some(1));
        assert_eq!(header, "qrun: last 1 of 2 lines\n");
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
        for code in [
            "\x1b[31m",
            "\x1b[1;38:5:9m",
            "\x1b[m",
            "\x1b[K",
            "\x1b(B",
            "\u{9b}31m",
            "\u{9d}",
            "\x0e",
            "\x0f",
        ] {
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
    fn a_cut_line_with_codes_takes_back_what_a_line_before_it_has_set() {
        let long = "z".repeat(LINE);
        let cut = format!("{} [1 more characters] {}", &long[..HALF], &long[..HALF]);
        for opened in ["\x1b[31mred", "\x1b(0lqk", "\x0elqk", "\u{9b}31mred"] {
            for closing in ["\x1b[0m", "\x1b(B", "\x0f", "\u{9b}0m"] {
                let log = format!("{opened}\nz{long}{closing}\nz{long}{closing}\nplain");
                let (_, lines) = printed(&log, None);
                let reset = format!("{cut}{RESET}");
                assert_eq!(lines, [opened, &reset, &cut, "plain"]);
                // The line that sets it is not printed.
                assert_eq!(printed(&log, Some(3)).1, [&cut, &cut, "plain"]);
            }
            // The job itself has not taken it back.
            let (_, lines) = printed(format!("{opened}\nz{long}\nplain"), None);
            assert_eq!(lines, [opened, &cut, "plain"]);
        }
        // All of the text fits, but the codes are left out all the same.
        let codes = "\x1b[0m".repeat(LINE);
        let (_, lines) = printed(format!("\x1b[31mred\n{codes}text\nplain"), None);
        assert_eq!(lines[1..], [format!("text{RESET}"), "plain".into()]);
    }

    /// As a job on Linux leaves them that empties its log.
    #[test]
    fn nul_bytes_side_by_side_are_left_out_and_counted() {
        for nuls in [2, LINE + 1, PIECE - 5, PIECE, 2 * PIECE + 1] {
            let log = format!("oops\n{}last\n", "\0".repeat(nuls));
            let (header, lines) = printed(&log, None);
            let (first, second) = header.split_once('\n').unwrap();
            assert_eq!(first, "qrun: 2 lines");
            let left_out = format!("qrun: {nuls} NUL bytes left out");
            assert!(second.starts_with(&left_out), "{second}");
            let lost = "lost (>&2 is safe)\n";
            assert_eq!(second.ends_with(lost), cfg!(target_os = "linux"));
            assert_eq!(second.matches('\n').count(), 1);
            assert_eq!(lines, ["oops", "last"]);
            // Said also when they are before the lines that are printed.
            let (header, lines) = printed(log + "a\nb\n", Some(1));
            assert!(header.contains(&left_out), "{header}");
            assert_eq!(lines, ["b"]);
        }
        // Separators are the job's own.
        let (header, lines) = printed("a\0b\0\n\0c", None);
        assert_eq!((&*header, &*lines[0]), ("qrun: 2 lines\n", "a\0b\0"));
        assert_eq!(lines[1], "\0c");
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
    fn codes_alone_do_not_overwrite_a_line() {
        for (log, text) in [
            ("FAILED x\r\x1b[0m\n", "FAILED x\x1b[0m"),
            // As git and rg colour a line that ends in `\r\n`.
            (
                "\x1b[32m+\x1b[m\x1b[32mnew\x1b[m\x1b[41m\r\x1b[m\n",
                "\x1b[32m+\x1b[m\x1b[32mnew\x1b[m\x1b[41m\x1b[m",
            ),
            ("\x1b[1m\x1b[31mbar\r\x1b[0m\n", "\x1b[1m\x1b[31mbar\x1b[0m"),
            (
                "text\r\x1b[1m\r\x1b(B\r\u{9b}m\r\n",
                "text\x1b[1m\x1b(B\u{9b}m",
            ),
            // Codes that erase something else.
            ("text\r\x1b[1K", "text\x1b[1K"),
            ("text\r\x1b[32;2K", "text\x1b[32;2K"),
            // A progress bar is there once, in its last state.
            (
                "1%\r\x1b[32m50%\r\x1b[32m100%\r\x1b[0m\n",
                "\x1b[32m100%\x1b[0m",
            ),
            ("1%\r\x1b[32m100%\x1b[0m\n", "\x1b[32m100%\x1b[0m"),
            ("1%\r\x1b[32m\r100%\x1b[0m\n", "\x1b[32m100%\x1b[0m"),
        ] {
            assert_eq!(line(log), text, "{log:?}");
        }
    }

    #[test]
    fn a_code_that_erases_the_line_overwrites_it() {
        for erase in [
            "\x1b[K",
            "\x1b[0K",
            "\x1b[2K",
            "\u{9b}K",
            "\x1b[J",
            "\x1b[m\x1b[K",
        ] {
            assert_eq!(line(format!("error\r{erase}\n")), erase);
            assert_eq!(
                line(format!("50%\r{erase}done\r\n")),
                format!("{erase}done")
            );
            // What is written after it is a line like any other.
            let log = format!("50%\r{erase}done\r\x1b[0m\n");
            assert_eq!(line(log), format!("{erase}done\x1b[0m"));
        }
    }

    /// Wherever a piece ends in the codes after a `\r`, they mean the same.
    #[test]
    fn codes_after_a_carriage_return_can_be_split() {
        for (codes, blank) in [("\x1b[1;31m\x1b(B", false), ("\x1b[m\x1b[2K", true)] {
            for before in 0..=codes.len() + 1 {
                let old = "a".repeat(PIECE - before);
                let log = format!("{old}\r{codes}");
                let cut = format!(
                    "{0} [{1} more characters] {0}",
                    &old[..HALF],
                    old.len() - LINE
                );
                let shown = if blank { codes } else { &cut };
                assert_eq!(line(&log), shown, "{codes:?} {before}");
                assert_eq!(
                    line(log + "new"),
                    format!("{codes}new"),
                    "{codes:?} {before}"
                );
            }
        }
    }

    #[test]
    fn the_codes_that_are_held_are_bounded() {
        let codes = "\r\x1b[0m".repeat(PIECE);
        let mut held = Line::default();
        held.add(b"text");
        held.add(codes.as_bytes());
        assert_eq!((held.held.len(), held.held_chars), (LINE, 4 * PIECE));
        // So many are left out, as in any line, and the text stays.
        assert_eq!(line(format!("text{codes}\n")), "text");
        assert_eq!(line(format!("text{codes}new\n")), "new");
        let (_, lines) = printed(format!("\x1b[31mred\ntext{codes}\nplain"), None);
        assert_eq!(lines[1..], [format!("text{RESET}"), "plain".into()]);
        // The text itself fits, with its codes it does not.
        let long = "x".repeat(LINE - 1);
        assert_eq!(line(format!("{long}\r\x1b[0m\n")), long);
    }

    #[test]
    fn an_overwritten_line_takes_back_what_a_line_before_it_has_set() {
        let red = "\x1b[31mred";
        let long = "z".repeat(LINE + 1);
        let cut = format!("{0} [1 more characters] {0}", &long[..HALF]);
        for closing in ["\x1b[0m", "\x1b(B", "\x0f", "\u{9b}0m"] {
            for lost in [
                format!("{closing}10%\r"),
                format!("{closing}10%\r15%\r\r"),
                format!("{closing}{long}\r"),
                format!("{closing}{}\r", "z".repeat(2 * PIECE)),
            ] {
                let (_, lines) = printed(format!("{red}\n{lost}20%\n{lost}30%\nplain"), None);
                assert_eq!(lines, [red, &format!("{RESET}20%"), "30%", "plain"]);
                // Once is enough, also if the last text is cut and had codes.
                let (_, lines) = printed(format!("{red}\n{lost}{long}{closing}\nplain"), None);
                assert_eq!(lines, [red, &format!("{RESET}{cut}"), "plain"]);
                // No printed line had codes.
                let (_, lines) = printed(format!("{red}\n{lost}20%\nplain"), Some(2));
                assert_eq!(lines, ["20%", "plain"]);
            }
        }
        // The codes of the last text come after those that are lost, so they count.
        let green = "\x1b[32m20%";
        let log = format!("{red}\n\x1b[0m10%\r{green}\nmore\n\x1b[0m10%\r20%\nplain");
        let (_, lines) = printed(log, None);
        let (first, last) = (format!("{RESET}{green}"), format!("{RESET}20%"));
        assert_eq!(lines, [red, &first, "more", &last, "plain"]);
        // The job itself has not taken it back.
        let (_, lines) = printed(format!("{red}\n10%\r20%\nplain\r\n"), None);
        assert_eq!(lines, [red, "20%", "plain"]);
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
            let nuls = 0;
            let tail = Tail {
                total,
                shown,
                cut,
                nuls,
            };
            let header = tail.header();
            assert!(header.len() < HEADER, "{header}");
        }
    }
}
