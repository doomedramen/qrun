# What qrun assumes about the built-in pueue without checking it

Date 2026-12-24. Track: the pueue boundary. The question: which assumptions of qrun about
pueue's daemon are wrong or unchecked, what would a newer version of the crates change, and is
what they are built on still maintained? The faults inside pueue itself are in
[an earlier finding](2026-12-24-pueue-faults-that-reach-qrun.md) and are not repeated.

## Answer

| | What was found | Goes to |
|---|---|---|
| 1 | A command that gets no answer deletes the log of the daemon that is alive, and then names that log in its error | new ticket |
| 2 | On Linux, a job that writes with `> /dev/stderr` probably empties its own log (not run) | new ticket |
| 3 | Whether a job can start depends on the caller's `PATH` holding `sh` | `2026-12-24-job-that-never-started.md` |
| 4 | `chrono`, which is part of pueue's interface, is no longer maintained; `cargo install` ignores the lock file | `2026-12-24-ship-dependency-licences.md` |

## How this was found

`src/pueue.rs`, `src/daemon.rs` and `src/jobs.rs` read against the source of `pueue` 4.0.5 and
`pueue-lib` 0.32.0. Runs on macOS (Darwin 27.2.0) with a release build of `main` (at `ba11c81`) and
private `QRUN_HOME`s. Nothing was run on Linux.

## 1. The log of a daemon that is alive is deleted

`start` in `src/daemon.rs` deletes `daemon.log` when it is over 1 MB, before it looks whether a daemon
is alive. `ensure` calls `start` whenever the daemon gives no answer, so also for one that is frozen
or slow. With 1.1 MB added to `daemon.log` and the daemon stopped by `kill -STOP`:

```
$ qrun status        (20 s, exit 2)
qrun: the daemon is not available: no answer in 10s from process 72107: no answer within 5s, log .../daemon.log
$ ls .../daemon.log
ls: .../daemon.log: No such file or directory
```

After `kill -CONT` the daemon worked again, and wrote on into the deleted file (`lsof` shows it).
The log stays missing until the next daemon starts.

The commands also fill the log. While `start` waits, it connects to the socket every 20 ms and hangs
up without a word (`unreachable`), and pueue writes a warning of seven lines or more for each. With
the file `shared_secret` moved away, one `status` made 788 warnings, and the log grew from 484 to
225,852 bytes in 10 seconds. So about five commands against a daemon in that state are enough to
delete the log that would explain it.

## 2. Reopening `/dev/stderr`

pueue gives a job its log file as output, not a pipe (`create_log_file_handles` in `pueue-lib`).
Scripts often write `echo message > /dev/stderr`. On macOS that is a copy of the open file, and all
five lines of a job that did this, and the same with `/dev/stdout`, arrived in order. On Linux
`/dev/stderr` leads to `/proc/self/fd/2`, and opening that opens the file itself again, from the
start, and `>` empties it. This is from memory of how Linux works, not from a run or a source.

What follows was provoked on macOS by a job that writes to its log by path, which has the same effect:
`seq 1000; echo oops > THE_LOG; echo last`. The exit code was right, but `run` printed 2 lines: `oops`,
then a line of NUL bytes with `last` at its end. The 1000 lines were gone, and the saved log was 3898
bytes, of which 10 were not NUL. The docs say that the saved log keeps every byte
([run](../features/run.md), "Output").

Any queue that gives a job a file has this, and so does `CMD 2> file` in a shell. A pipe does not.

## 3. `sh` is looked up in the caller's `PATH`

The daemon starts each job as `sh`, without a path, in the environment of the caller:

- `PATH=/nonexistent qrun run -- /bin/echo hi` gave `Failed to spawn child 0 with err: ...
  NotFound`, `error (exit 1)`. Run directly, that command works.
- With another program called `sh` first in `PATH`, that one ran, twice for each job: for qrun's own
  lines that record the job, and for the command.
- With no `PATH` at all the job ran.

`/bin/sh` for qrun's own lines would do. pueue takes any program there (`shell_command`).

## 4. What pueue is built on

- **pueue**: 4.0.5 and 0.32.0 (2026-11-18) are the newest on crates.io, and `main` has no commit
  after them. Nothing to follow now.
- **chrono**: [deprecated by its maintainer](https://github.com/chronotope/chrono/issues/1768), and in
  the RustSec database since 2026-09-14 as unmaintained
  ([RUSTSEC-2026-0543](https://rustsec.org/advisories/RUSTSEC-2026-0543)), with `jiff` or `time` as
  replacements. It is not a security hole. qrun cannot leave it alone: the times in `Task` of
  `pueue-lib` are chrono's types. A search of pueue's issues for chrono or jiff shows no plan to
  move. When pueue does, `src/pueue.rs`, `src/jobs.rs` and `src/cmd.rs` change with it.
- `cargo deny --offline check advisories` (database of 2026-12-19) reports this one advisory for all of
  `Cargo.lock`, and fails because of it. A release check of that kind needs a written exception.
- `cargo install qrun` takes the newest matching version of every crate, not those in `Cargo.lock`,
  unless `--locked` is given. The exact pins cover only the two pueue crates. pueue's own users
  hit builds broken that way ([#523](https://github.com/Nukesor/pueue/issues/523), "Install fails
  without `--locked`").
- The crate `pueue` has no Cargo features. Its client's table code and its TLS (`rustls`, `ring`,
  `rcgen`) cannot be left out, though qrun uses neither.

For whoever moves the pin, this is what qrun uses beyond the messages: `pueue::daemon::run`,
`pueue::tracing::install_tracing`, the fields of `Settings`, the public fields of `BlockingClient`,
`send_bytes` and `receive_bytes`, `get_log_path`, the variables `PUEUE_GROUP` and `PUEUE_WORKER_ID`,
the form of `state.json`, and the rule by which pueue picks the next job (`mark_killed` in
`src/jobs.rs` repeats it).

## What held

- **The cost of waiting.** Each waiting `run` asks for the whole queue every 250 ms, and the answer
  holds the environment of every job. Measured over 8 seconds on an M2 Pro: one waiter cost 0.06 s of
  CPU, daemon included; eight waiters on eight jobs (31 KB for each answer) cost 0.52 s. That is under
  1% of one core for each waiter, and the cost for each question did not grow with the queue.
  Larger queues were not measured.
- Double braces, `<`, `&` and quotes in a command arrive as written, although pueue puts the command
  through a template. So did an argument of 200,000 single quotes, which quoting makes four times as
  long.
- Jobs start in the order in which they were queued, although pueue gives its ids again: a new id is
  always above those of all live tasks (read in `add_task` and `get_next_task_id`).
- After about 20 jobs and several hundred connections the daemon had no more than 12 open files and
  used 23 MB.
