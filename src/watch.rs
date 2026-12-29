//! `qrun status --watch`: the table of `status` for a person at a terminal, drawn again every second
//! (docs/features/status.md, "Watching").
//!
//! Nothing about the terminal is changed: no mode, no second screen, no hidden cursor. So there is nothing to
//! put back, and a signal, also KILL, ends it as it ends any program. That is why it needs none of `stopped`.
//! Each table is written at the top of the window, over the last one, with the cursor on the line below it.
#![deny(clippy::print_stdout, clippy::print_stderr)]
use crate::cmd;
use crate::config;
use crate::fmt;
use crate::launch;
use crate::out;
use crate::project::Projects;
use crate::pueue::{Client, Error, Result};
use chrono::{Local, Utc};
use libc::c_int;
use std::io::{self, IsTerminal};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

const PAUSE: Duration = Duration::from_secs(1);
/// How long the result of a `Search` counts. On macOS each search takes two new processes.
const SEARCH_AGAIN: Duration = Duration::from_secs(10);

/// Set when this process goes on after Ctrl-Z: the shell has written to the window meanwhile.
static CONTINUED: AtomicBool = AtomicBool::new(false);

extern "C" fn continued(_: c_int) {
    CONTINUED.store(true, Ordering::SeqCst);
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Size {
    rows: usize,
    pub columns: usize,
}

impl Size {
    /// That of the terminal on stdout. If there is none, or it does not know its size, the usual one.
    pub fn now() -> Size {
        // SAFETY: a `winsize` of zeros is valid, and the pointer is to one.
        let size = unsafe {
            let mut size: libc::winsize = std::mem::zeroed();
            libc::ioctl(libc::STDOUT_FILENO, libc::TIOCGWINSZ, &raw mut size);
            size
        };
        let or = |n: u16, usual| if n == 0 { usual } else { n.into() };
        Size {
            rows: or(size.ws_row, 24),
            columns: or(size.ws_col, 80),
        }
    }

    /// Whether a window that was of size `before` may show lines again that had left it at the top.
    fn has_grown(self, before: Size) -> bool {
        self.rows > before.rows || self.columns > before.columns
    }
}

/// A line without control characters, cut so that it takes one row of the window. No character takes more than
/// two columns, and one that is not ASCII is taken for one that does: how wide it is depends on the terminal. The last
/// column stays free, because some terminals erase it with what comes after it.
fn fit_width(line: &str, columns: usize) -> String {
    let most = columns.saturating_sub(1);
    let width = |c: char| if c.is_ascii() { 1 } else { 2 };
    if line.chars().map(width).sum::<usize>() <= most {
        return line.into();
    }
    let mut used = width('…');
    let mut cut: String = line
        .chars()
        .take_while(|c| {
            used += width(*c);
            used <= most
        })
        .collect();
    if most >= width('…') {
        cut.push('…');
    }
    cut
}

/// The time and the table as they fit into the window, with the last row left for the cursor.
fn fit(time: &str, table: &str, size: Size) -> Vec<String> {
    let mut lines: Vec<String> = [time]
        .into_iter()
        .chain(table.lines())
        .map(String::from)
        .collect();
    let most = size.rows.saturating_sub(1).max(1);
    if lines.len() == 2 && most == 1 {
        // What stands there instead of a table says more than the time.
        lines.remove(0);
    } else if lines.len() > most {
        // Two lines are none of a task: the time and the header.
        let tasks = lines.len() - 2;
        lines.truncate(most - 1);
        let more = tasks - lines.len().saturating_sub(2);
        lines.push(format!("… {more} more"));
    }
    lines.iter().map(|l| fit_width(l, size.columns)).collect()
}

/// What draws these lines at the top of the window, over what is there. Each line erases what is left of an
/// older one, and the last also what is below it. So nothing is ever empty in between, and nothing flickers.
/// All ends with a newline, because stdout is written up to the last one in one piece.
///
/// `afresh`: what the window shows is not the last table. The rows down to the cursor are then moved out of it
/// first, to where the terminal keeps old lines.
fn drawing(lines: &[String], size: Size, afresh: bool) -> String {
    let away = if afresh { size.rows - 1 } else { 0 };
    format!(
        "{}\x1b[H{}\x1b[J\n",
        "\n".repeat(away),
        lines.join("\x1b[K\n")
    )
}

/// When it was looked which process still runs as the daemon, and that process, if there is one.
type Search = Option<(Instant, Option<u32>)>;

/// The process that still runs as the daemon while nothing listens on its socket, as when its directory was moved:
/// what `look` finds, or what it found a short time ago.
fn lost(search: &mut Search, look: impl FnOnce() -> Option<u32>) -> Option<u32> {
    // SAFETY: no pointers. Signal 0 is not sent.
    let lives = |pid| unsafe { libc::kill(pid as libc::pid_t, 0) } == 0;
    let counts =
        |(at, pid): &(Instant, Option<u32>)| at.elapsed() < SEARCH_AGAIN && pid.is_none_or(lives);
    search.take_if(|s| !counts(s));
    search.get_or_insert_with(|| (Instant::now(), look())).1
}

/// What is to be seen now below the time.
fn table(
    client: &Client,
    projects: &mut Projects,
    search: &mut Search,
    columns: usize,
) -> Result<String> {
    Ok(match client.look()? {
        Ok(now) => {
            // The next daemon that is gone may be another one.
            *search = None;
            let tasks = cmd::unfinished(now.tasks);
            projects.read(&tasks);
            cmd::table(&tasks, projects, Utc::now(), columns)
        }
        Err(silence) if silence.listens => {
            let reason = fmt::plain(&fmt::one_line(&silence.reason));
            format!("qrun: the daemon does not answer: {reason}\n")
        }
        Err(_) => match lost(search, || launch::running(&config::daemon_dir())) {
            // Short enough for 80 columns.
            Some(pid) => format!(
                "qrun: the daemon runs (process {pid}), but cannot be reached; see qrun status\n"
            ),
            None => "qrun: queue empty (no daemon)\n".into(),
        },
    })
}

/// Whether a person can see it. Gemini CLI gives a terminal to every command that its agent runs. Codex gives
/// one on request, and says with `dumb` that it takes no codes; nothing could be drawn in place there.
fn has_a_watcher() -> bool {
    let dumb = std::env::var_os("TERM").is_some_and(|t| t == "dumb");
    io::stdout().is_terminal() && !dumb && !config::gemini_cli()
}

/// Show the table until a signal ends this process. It asks the daemon without starting one, takes no lock, and
/// leaves no trace for a repeated `status`.
pub fn watch(json: bool) -> Result<i32> {
    if json || !has_a_watcher() {
        return Err(Error::fail(
            "qrun: --watch is for a person at a terminal; to wait for a task: qrun wait ID",
        ));
    }
    // SAFETY: the handler only sets an atomic. This is before the first drawing, which begins afresh anyway.
    unsafe {
        let handler = continued as extern "C" fn(c_int) as *const () as usize;
        libc::signal(libc::SIGCONT, handler);
    }
    let client = Client::new();
    let mut before = None;
    let mut projects = Projects::default();
    let mut search = None;
    loop {
        let table = table(&client, &mut projects, &mut search, Size::now().columns)?;
        let time = Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
        let size = Size::now();
        let grown = before.is_none_or(|before| size.has_grown(before));
        // Asked last, so that hardly any time is left for a Ctrl-Z in between.
        let afresh = CONTINUED.swap(false, Ordering::SeqCst) || grown;
        if !out::stdout(drawing(&fit(&time, &table, size), size, afresh))? {
            return Ok(0);
        }
        before = Some(size);
        std::thread::sleep(PAUSE);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn size(rows: usize, columns: usize) -> Size {
        Size { rows, columns }
    }

    #[test]
    fn a_line_takes_one_row_whatever_is_in_it() {
        assert_eq!(fit_width("abcdef", 7), "abcdef");
        assert_eq!(fit_width("abcdefg", 7), "abcd…");
        // Each of them may take two columns.
        assert_eq!(fit_width("日本語", 7), "日本語");
        assert_eq!(fit_width("日本語", 6), "日…");
        for columns in 1..4 {
            assert!(fit_width("日本語", columns).chars().count() * 2 < columns.max(2));
        }
    }

    #[test]
    fn a_low_window_says_how_many_tasks_are_left_out() {
        let table = "HEAD\n1\n2\n3\n";
        let lines = |rows| fit("time", table, size(rows, 80)).join(",");
        assert_eq!(lines(6), "time,HEAD,1,2,3");
        assert_eq!(lines(5), "time,HEAD,1,… 2 more");
        assert_eq!(lines(4), "time,HEAD,… 3 more");
        assert_eq!(lines(3), "time,… 3 more");
        assert_eq!(lines(2), "… 3 more");
        assert_eq!(lines(1), "… 3 more");
        let empty = |rows| fit("time", "empty\n", size(rows, 80)).join(",");
        assert_eq!([empty(3), empty(2)], ["time,empty", "empty"]);
    }

    #[test]
    fn a_process_is_searched_again_once_it_has_ended_or_the_answer_is_old() {
        let own = Some(std::process::id());
        // An answer that does not get old while this test runs.
        let new = |pid| Some((Instant::now() + Duration::from_secs(3600), pid));
        let not_again = || panic!("asked again");
        assert_eq!(lost(&mut None, || own), own);
        assert_eq!(lost(&mut new(None), not_again), None);
        assert_eq!(lost(&mut new(own), not_again), own);
        // No system gives a process this number.
        assert_eq!(lost(&mut new(Some(i32::MAX as u32)), || None), None);
        let old = Instant::now().checked_sub(SEARCH_AGAIN);
        assert_eq!(lost(&mut old.map(|at| (at, None)), || own), own);
    }

    #[test]
    fn only_a_window_that_grows_can_show_old_lines_again() {
        let before = size(24, 80);
        assert!(size(25, 80).has_grown(before) && size(20, 81).has_grown(before));
        assert!(!before.has_grown(before) && !size(20, 70).has_grown(before));
    }
}
