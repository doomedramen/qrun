use clap::{Parser, Subcommand};
use qrun::pueue::Error;
use qrun::{cmd, config, daemon, out};
use std::path::PathBuf;

#[derive(Parser)]
#[command(
    name = "qrun",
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
        #[arg(last = true, required = true, value_name = "CMD")]
        cmd: Vec<String>,
    },
    /// Wait for a task, print the tail of its output, exit with its exit code
    Wait {
        id: u64,
        /// Lines of output to print [default: 60, or fewer if they are very long]
        #[arg(long)]
        tail: Option<usize>,
    },
    /// Show queued and running tasks
    Status {
        #[arg(long)]
        json: bool,
    },
    /// Path of a task's full log
    Log {
        id: u64,
        /// Print the log instead of its path
        #[arg(long)]
        print: bool,
    },
    /// Cancel a queued or running task
    Cancel { id: u64 },
    /// Run the daemon in the foreground until SIGTERM. The other commands start it by themselves
    #[command(hide = true)]
    Daemon,
    /// Start the daemon as a process of its own. Where no service manager does it, the other commands use this
    #[command(hide = true)]
    DetachDaemon,
}

fn main() {
    let cli = Cli::try_parse().unwrap_or_else(|e| {
        // The text of --help and --version counts as an error here, but goes to stdout.
        let code = if e.use_stderr() { Error::QRUN } else { 0 };
        let _ = e.print();
        std::process::exit(code)
    });
    if let Some(line) = config::other_users_home() {
        let _ = out::stderr(line + "\n");
    }
    let group = |given| config::group(given).map_err(Error::fail);
    let result = match cli.command {
        Command::Run {
            group: g,
            tail,
            dir,
            cmd: c,
        } => group(g).and_then(|g| cmd::run(&g, tail, dir.as_deref(), &c)),
        Command::Submit {
            group: g,
            dir,
            cmd: c,
        } => group(g).and_then(|g| cmd::submit(&g, dir.as_deref(), &c)),
        Command::Wait { id, tail } => cmd::wait(id, tail),
        Command::Status { json } => cmd::status(json),
        Command::Log { id, print } => cmd::log(id, print),
        Command::Cancel { id } => cmd::cancel(id),
        Command::Daemon => daemon::run(),
        Command::DetachDaemon => daemon::detach(),
    };
    match result {
        Ok(code) => std::process::exit(code),
        Err(e) => {
            out::error(&e);
            std::process::exit(e.code);
        }
    }
}
