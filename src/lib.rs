//! The parts of the program `qrun`, as a library only so that they can be tested. It is no public interface:
//! anything in it can change or go in any version, without notice. Use the program.

pub mod cmd;
pub mod config;
pub mod daemon;
pub mod deadlock;
pub mod fmt;
pub mod holders;
pub mod input;
pub mod jobs;
pub mod launch;
pub mod lost;
pub mod out;
pub mod owner;
pub mod place;
pub mod project;
pub mod pueue;
pub mod quote;
pub mod results;
pub mod sandbox;
pub mod status_last;
pub mod stopped;
pub mod tail;
pub mod tree;
pub mod waited;
pub mod watch;
