use clap::{Parser, Subcommand};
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
        /// Queue group (its limit comes from ~/.config/qrun/config.toml)
        #[arg(short, long, env = "QRUN_GROUP", default_value = config::DEFAULT_GROUP)]
        group: String,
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
        #[arg(short, long, env = "QRUN_GROUP", default_value = config::DEFAULT_GROUP)]
        group: String,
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
}

fn main() {
    let cli = Cli::parse();
    let result = match cli.command {
        Command::Run {
            group,
            tail,
            dir,
            cmd: c,
        } => cmd::run(&group, tail, dir.as_deref(), &c),
        Command::Submit { group, dir, cmd: c } => cmd::submit(&group, dir.as_deref(), &c),
        Command::Wait { id, tail } => cmd::wait(id, tail),
        Command::Status { json } => cmd::status(json),
        Command::Log { id, print } => cmd::log(id, print),
        Command::Cancel { id } => cmd::cancel(id),
        Command::Daemon => daemon::run(),
    };
    match result {
        Ok(code) => std::process::exit(code),
        Err(e) => {
            out::error(&e);
            std::process::exit(e.code);
        }
    }
}
