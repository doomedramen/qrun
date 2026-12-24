//! Writes to stdout and stderr. `println!` and `eprintln!` panic when they cannot write, and the exit
//! code of a panic says nothing about the job (docs/architecture.md, "Exit codes").
use crate::pueue::{Error, Result};
use std::io::{self, ErrorKind, Write};

/// Write what a command was asked for. False if its reader went away, which is not an error.
pub fn stdout(text: impl AsRef<[u8]>) -> Result<bool> {
    write("stdout", io::stdout(), text.as_ref())
}

/// Write a note. False if its reader went away, which is not an error.
pub fn stderr(text: impl AsRef<[u8]>) -> Result<bool> {
    write("stderr", io::stderr(), text.as_ref())
}

/// Print an error. If that fails too, only the exit code is left to tell of it.
pub fn error(e: &Error) {
    let _ = stderr(format!("{}\n", e.msg));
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
