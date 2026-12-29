//! Writes to stdout and stderr. `println!` and `eprintln!` panic when they cannot write, and the exit
//! code of a panic says nothing about the job (docs/architecture.md, "Exit codes").
use crate::fmt::plain;
use crate::pueue::{Error, Result};
use std::io::{self, ErrorKind, Write};

/// Write what a command was asked for. False if its reader went away, which is not an error.
pub fn stdout(text: impl AsRef<[u8]>) -> Result<bool> {
    write("stdout", io::stdout(), text.as_ref())
}

/// Write a note of one or more lines. False if its reader went away, which is not an error. It can hold a path or
/// what another program said, so each line is `plain`.
pub fn stderr(text: impl AsRef<str>) -> Result<bool> {
    let lines: Vec<String> = text.as_ref().split('\n').map(plain).collect();
    write("stderr", io::stderr(), lines.join("\n").as_bytes())
}

/// Write a short note that nothing may depend on: whether it can be written is not said, only whether it
/// was tried. False if stderr takes nothing now, such as a full pipe that nobody reads: a write would block.
pub fn stderr_unless_blocked(text: &str) -> bool {
    let answers = stderr_takes_now();
    if answers {
        let _ = stderr(text);
    }
    answers
}

/// Whether stderr takes a short note now, or refuses it at once. May be called in a signal handler.
pub fn stderr_takes_now() -> bool {
    let mut to = libc::pollfd {
        fd: libc::STDERR_FILENO,
        events: libc::POLLOUT,
        revents: 0,
    };
    // SAFETY: one valid place, as the number says. It does not wait. Its answer also counts a stderr that
    // is gone, where a write fails at once.
    unsafe { libc::poll(&raw mut to, 1, 0) == 1 }
}

/// Print an error. If that fails too, only the exit code is left to tell of it.
pub fn error(e: &Error) {
    let _ = stderr(format!("{}\n", plain(&e.msg)));
}

fn write(name: &str, mut to: impl Write, text: &[u8]) -> Result<bool> {
    match to.write_all(text).and_then(|()| to.flush()) {
        Ok(()) => Ok(true),
        // A socket, which some callers use as a pipe, can answer with the second.
        Err(e) if matches!(e.kind(), ErrorKind::BrokenPipe | ErrorKind::ConnectionReset) => {
            Ok(false)
        }
        Err(e) => Err(Error::fail(format!("qrun: cannot write to {name}: {e}"))),
    }
}
