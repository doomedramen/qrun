use clap::error::{ContextKind, ContextValue};
use clap::{Parser, Subcommand};
use qrun::pueue::Error;
use qrun::{cmd, config, daemon, out, owner, watch};
use std::path::PathBuf;

/// The README shows the same text, and `tests/docs.rs` compares them.
const INSTRUCTIONS: &str = include_str!("instructions.md");

#[derive(Parser)]
#[command(
    name = "qrun",
    bin_name = "qrun",
    version,
    about = "Queue heavy jobs on one machine, with little output. Backed by pueue."
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Queue a command, wait for it, print the tail of its output, exit with its exit code
    Run {
        /// Queue group, with its limit in ~/.config/qrun/config.toml [default: QRUN_GROUP, or heavy]
        #[arg(short, long)]
        group: Option<String>,
        /// Lines of output to print [default: 60, or fewer if they are very long]
        #[arg(long)]
        tail: Option<usize>,
        /// Directory to run in (default: current)
        #[arg(short = 'C', long)]
        dir: Option<PathBuf>,
        /// Command to run, with its arguments
        #[arg(last = true, required = true, value_name = "CMD")]
        cmd: Vec<String>,
    },
    /// Queue a command and print only its task id
    Submit {
        /// Queue group, with its limit in ~/.config/qrun/config.toml [default: QRUN_GROUP, or heavy]
        #[arg(short, long)]
        group: Option<String>,
        /// Directory to run in (default: current)
        #[arg(short = 'C', long)]
        dir: Option<PathBuf>,
        /// Command to run, with its arguments
        #[arg(last = true, required = true, value_name = "CMD")]
        cmd: Vec<String>,
    },
    /// Wait for a task, print the tail of its output, exit with its exit code
    Wait {
        /// Task id: the number that run and submit print
        id: u64,
        /// Lines of output to print [default: 60, or fewer if they are very long]
        #[arg(long)]
        tail: Option<usize>,
    },
    /// Show queued and running tasks
    Status {
        /// Print every task as JSON, always in full: a repeated plain status prints one line without ids
        #[arg(long)]
        json: bool,
        /// For a person at a terminal: show the table until Ctrl-C, and draw it again every second
        #[arg(long)]
        watch: bool,
    },
    /// Path of a task's full log
    Log {
        /// Task id: the number that run and submit print
        id: u64,
        /// Print the log instead of its path
        #[arg(long)]
        print: bool,
    },
    /// Cancel a queued or running task
    Cancel {
        /// Task id: the number that run and submit print
        id: u64,
    },
    /// Print instructions that teach AI agents to use qrun, for a project's AGENTS.md
    Instructions,
    /// Run the daemon in the foreground until SIGTERM. The other commands start it by themselves
    #[command(hide = true)]
    Daemon,
    /// Start the daemon as a process of its own. Where no service manager does it, the other commands use this
    #[command(hide = true)]
    DetachDaemon,
}

/// Keeps a usage error short, whatever the arguments are, and true (docs/features/run.md, "Errors").
fn short_usage_error(e: &mut clap::Error) {
    let context: Vec<_> = e.context().map(|(k, v)| (k, v.clone())).collect();
    for (kind, value) in context {
        let value = match value {
            // An argument, as it was given.
            ContextValue::String(s) => ContextValue::String(cmd::short_command(&s)),
            // After `--` stands a command or an id, never an option, so this tip leads to a wrong job.
            ContextValue::StyledStrs(mut tips) if kind == ContextKind::Suggested => {
                tips.retain(|t| !t.to_string().starts_with("to pass "));
                if tips.is_empty() {
                    e.remove(kind);
                    continue;
                }
                ContextValue::StyledStrs(tips)
            }
            _ => continue,
        };
        e.insert(kind, value);
    }
}

fn main() {
    // First of all: an upgrade can replace the file at any time.
    daemon::remember_program();
    let cli = Cli::try_parse().unwrap_or_else(|mut e| {
        short_usage_error(&mut e);
        // The text of --help and --version counts as an error here, but goes to stdout.
        let code = if e.use_stderr() { Error::QRUN } else { 0 };
        let _ = e.print();
        std::process::exit(code)
    });
    let other_home = match cli.command {
        // It has nothing to do with a queue.
        Command::Instructions => None,
        _ => {
            let code = Error::DAEMON;
            let home = config::other_users_home().map_err(|msg| Error { code, msg });
            home.and_then(|line| owner::check().map(|()| line))
                .unwrap_or_else(|e| {
                    out::error(&e);
                    std::process::exit(Error::QRUN)
                })
        }
    };
    if let Some(line) = other_home {
        let _ = out::stderr(line + "\n");
    }
    let group = |given| config::group(given).map_err(Error::fail);
    let result = match cli.command {
        Command::Run {
            group: g,
            tail,
            dir,
            cmd: c,
        } => group(g).and_then(|g| cmd::run(&g, tail, dir.as_deref(), &c, cmd::silence())),
        Command::Submit {
            group: g,
            dir,
            cmd: c,
        } => group(g).and_then(|g| cmd::submit(&g, dir.as_deref(), &c)),
        Command::Wait { id, tail } => cmd::wait(id, tail, cmd::silence()),
        Command::Status { json, watch: false } => cmd::status(json),
        Command::Status { json, watch: true } => watch::watch(json),
        Command::Log { id, print } => cmd::log(id, print),
        Command::Cancel { id } => cmd::cancel(id),
        Command::Instructions => out::stdout(INSTRUCTIONS).map(|_| 0),
        Command::Daemon => daemon::run(),
        Command::DetachDaemon => daemon::detach(),
    };
    match result {
        Ok(code) => std::process::exit(code),
        Err(e) => {
            out::error(&e);
            std::process::exit(Error::QRUN);
        }
    }
}
