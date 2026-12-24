# Status

- One user has one queue: without `QRUN_HOME`, a command with another `HOME` no longer starts a second daemon.
The current state of the project. This is the one place to look to see where things
stand. The merger updates it with each merge. Counts are never copied elsewhere: other
- One user has one queue: without `QRUN_HOME`, a command with another `HOME` no longer starts a second daemon.
files point here.

- One user has one queue: without `QRUN_HOME`, a command with another `HOME` no longer starts a second daemon.
## Now

- One user has one queue: without `QRUN_HOME`, a command with another `HOME` no longer starts a second daemon.
- **Current milestone**: 2. Hardened
- **Spec**: signed off 2026-12-24
- One user has one queue: without `QRUN_HOME`, a command with another `HOME` no longer starts a second daemon.

## Waiting on you
- One user has one queue: without `QRUN_HOME`, a command with another `HOME` no longer starts a second daemon.

This file keeps no list, so that it cannot go stale. Look in:
- One user has one queue: without `QRUN_HOME`, a command with another `HOME` no longer starts a second daemon.

- `tickets/needs-input/`: questions only you can answer. Write your answer under
- One user has one queue: without `QRUN_HOME`, a command with another `HOME` no longer starts a second daemon.
  `## Answer` in the ticket. The loop picks it up.
- `tickets/review/`, tickets with `owner: human`: merged work waiting for your review.
- One user has one queue: without `QRUN_HOME`, a command with another `HOME` no longer starts a second daemon.
- `tickets/draft/`: ideas for work, waiting for you to promote them to `open/`.
- `docs/decisions/`, records with status `to review`: decisions agents made.
- One user has one queue: without `QRUN_HOME`, a command with another `HOME` no longer starts a second daemon.

## What is built
- One user has one queue: without `QRUN_HOME`, a command with another `HOME` no longer starts a second daemon.

<!-- One line per finished piece, grouped by milestone, newest milestone first. -->
- One user has one queue: without `QRUN_HOME`, a command with another `HOME` no longer starts a second daemon.

### 2. Hardened
- One user has one queue: without `QRUN_HOME`, a command with another `HOME` no longer starts a second daemon.

- A queue file that cannot be read is kept, and qrun says what to do after a crash, with a command that also works in dash.
- One user has one queue: without `QRUN_HOME`, a command with another `HOME` no longer starts a second daemon.
- A usage error exits 125, empty names and variables are not taken as names, `status` keeps each task on one line and `cancel` says when a job had already ended.
- `cancel` names the unfinished jobs that a cancelled job waited for, so that they do not go on without a word.
- One user has one queue: without `QRUN_HOME`, a command with another `HOME` no longer starts a second daemon.
- A daemon that cannot save its queue no longer reports a passed job as killed, or a queued job as not queued.
- The docs say that a job on Linux that opens `/dev/stderr` or `/dev/stdout` empties its own log, and that `>&2` is safe; a test holds it.
- One user has one queue: without `QRUN_HOME`, a command with another `HOME` no longer starts a second daemon.
- `run` and `submit` say how many jobs are ahead, what a job was attached to and which result nobody has read; the header no longer names the log.
- A test's command no longer waits for the children of other tests.
- One user has one queue: without `QRUN_HOME`, a command with another `HOME` no longer starts a second daemon.
- The "do not poll" line of a repeated `status` says what is in the queue.
- The daemon and the test suite work on Linux, with and without a systemd user manager (CI run on `main` after this merge not yet looked at).
- One user has one queue: without `QRUN_HOME`, a command with another `HOME` no longer starts a second daemon.
- A job that never started is reported as that, not as a job that failed with exit 1.
- Two tests of the idle daemon no longer fail because of the machine's load.
- One user has one queue: without `QRUN_HOME`, a command with another `HOME` no longer starts a second daemon.
- A daemon that has nothing to do ends itself, so that an upgraded qrun takes effect without a restart of the machine.
- The loop's heavy commands are queued in qrun alone: `scripts/q` no longer puts them inside agentq's queue.
- One user has one queue: without `QRUN_HOME`, a command with another `HOME` no longer starts a second daemon.
- Every job has an empty input, so a job that reads it ends and no longer holds up its group.
- A workflow on GitHub runs the checks on macOS and on Linux with and without a systemd user manager, and checks the oldest supported Rust (first run started by this merge; result not yet looked at).
- One user has one queue: without `QRUN_HOME`, a command with another `HOME` no longer starts a second daemon.
- A job that calls `run` or `wait` for a group it holds is refused (exit 125) instead of waiting for itself for ever.
- A `run` or `wait` that would make jobs wait for each other's group for ever is refused (exit 125).
- One user has one queue: without `QRUN_HOME`, a command with another `HOME` no longer starts a second daemon.
- A reader of the output that goes away no longer makes qrun panic; `run` and `wait` still exit with the job's code.
- The test that compares a job with a shell no longer fails when the test program has extra files open, as on GitHub's macOS machine.
- One user has one queue: without `QRUN_HOME`, a command with another `HOME` no longer starts a second daemon.
- A finished job that nobody collected leaves the daemon, with its output and environment, after 7 days.
- `run` and `wait` print bounded output: at most 500 characters of a line and, without `--tail`, 25,000 for the whole; a log is read in pieces.
- One user has one queue: without `QRUN_HOME`, a command with another `HOME` no longer starts a second daemon.
- A cut line shows its start and its end, and `run` and `wait` always print the result line.

- One user has one queue: without `QRUN_HOME`, a command with another `HOME` no longer starts a second daemon.
### 1. Agreed behaviour

- One user has one queue: without `QRUN_HOME`, a command with another `HOME` no longer starts a second daemon.
- The tool is renamed from agentq to qrun (crate, binary, messages, environment variables, directories); MIT `LICENSE` added.
- A bad config file (unreadable, `groups` not a table, or a syntax error) is reported as one `qrun:` line with a reason, exit 125; only a missing file is ignored.
- One user has one queue: without `QRUN_HOME`, a command with another `HOME` no longer starts a second daemon.
- Proof that pueue's daemon can run inside our own binary: verdict go ([finding](docs/research/2026-12-24-built-in-daemon-proof.md)).
- qrun runs jobs through its own private pueue daemon (`qrun daemon`), started by itself on first use.
- One user has one queue: without `QRUN_HOME`, a command with another `HOME` no longer starts a second daemon.
- qrun talks to its daemon through `pueue-lib`; the `pueue` program is no longer needed. Output is saved byte for byte, daemon errors are one line, and a frozen daemon no longer blocks a command for ever.
- The daemon is launched by launchd (macOS) or a systemd user unit (Linux, not yet run there), at normal priority and limits, not inside the starter's sandbox.
- One user has one queue: without `QRUN_HOME`, a command with another `HOME` no longer starts a second daemon.
- A cancelled queued task is reported as cancelled, exit 130, to `run` and `wait`, instead of as a gone task.
- A `status` call that only repeats the last one is answered with one line.
- One user has one queue: without `QRUN_HOME`, a command with another `HOME` no longer starts a second daemon.
- `wait` and `log` say which task a saved result belongs to; saved results have unique names that do not depend on the time zone.
- The daemon-stop test no longer fails now and then: it waits for the stopped daemon to end.
- One user has one queue: without `QRUN_HOME`, a command with another `HOME` no longer starts a second daemon.
- The config file sets a group's limit on every command that queues a job.
- The loop queues its heavy commands through `scripts/q`, which uses the `qrun` built from `main` (dogfooding).
- One user has one queue: without `QRUN_HOME`, a command with another `HOME` no longer starts a second daemon.
- Every task has a number of qrun's own that is never given to a second job.
- `submit` writes the "queued" note on stderr; tasks added with a `pueue` client can no longer share an id with a job of qrun.
- One user has one queue: without `QRUN_HOME`, a command with another `HOME` no longer starts a second daemon.
- After a daemon crash (kill or panic), the next daemon ends the dead one's jobs before it starts any, so jobs do not overlap (macOS; not yet run on Linux).
- `scripts/overlap-demo.sh` shows two jobs overlapping without qrun and not with it.
- One user has one queue: without `QRUN_HOME`, a command with another `HOME` no longer starts a second daemon.

## Milestones
- One user has one queue: without `QRUN_HOME`, a command with another `HOME` no longer starts a second daemon.

| Milestone | State | Review pack |
- One user has one queue: without `QRUN_HOME`, a command with another `HOME` no longer starts a second daemon.
|---|---|---|
| 1. Agreed behaviour | signed off | [milestones/1-agreed-behaviour](milestones/1-agreed-behaviour/REPORT.md) |
- One user has one queue: without `QRUN_HOME`, a command with another `HOME` no longer starts a second daemon.
| 2. Hardened | in progress | |
| 3. Released | not started | |
- One user has one queue: without `QRUN_HOME`, a command with another `HOME` no longer starts a second daemon.
