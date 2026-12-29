---
title: Do not name a process of another container in the advice of a job without a record
status: done
milestone: 3. Released
priority: P3
area: daemon
created: 2026-12-26
raised-by: agent
owner: loop-implementer
branch: 2026-12-26-kill-advice-of-a-job-without-a-record
rejections: 0
---

## Problem

A job that cannot record itself says `... stop the daemon (kill N) ...` (`shell_command` in `src/jobs.rs`). N is the number of the
daemon as the daemon knows it. A command in another container that shares `QRUN_HOME` shows that line too, and there N is somebody else's
process or none. The line for a daemon that cannot be reached had the same fault, and now names a process only if
`lost::is_daemon_for` knows it. `another daemon is running (process N)` in `lifetime_lock` (`src/daemon.rs`) has such a number too, without
a `kill`. Found by reading the code, not tried.

## Acceptance criteria

- [x] No line tells anyone to `kill N`, or names process N as the daemon, unless N is that daemon for whoever reads the line.
- [x] A test in a PID namespace of its own shows it, as `a_number_from_another_container_is_not_named` does.

## Log

- 2026-12-26: raised in the follow-ups of `2026-12-24-tests-for-the-daemon.md`.
- 2026-12-26 (orchestrator): moved to milestone 3, because it is too rare to hold up the review of milestone 2; the review pack names it.
- 2026-12-29 (implementer): no line that can be read elsewhere names the number any more. It names the file that holds it, and says that the
  number counts where the daemon was started, perhaps in another container.
  - The job's own line (`shell_command`) and the line that commands print and save for such a job (`not_recorded` in `src/cmd.rs`, which said
    `stop the daemon with kill (its process id is in ...)` and so led to the same wrong number): the file is `pueue.pid`.
  - `another daemon is running` (`lifetime_lock`): the file is `daemon.lock`, because `pueue.pid` can be missing or left by a dead daemon
    then. `lost::is_daemon_for` is not used here, for two reasons. The line also goes into `daemon.log`, which a command in another container
    reads. And where both daemons are process 1 of their containers, it would take the one that asks for the other.
  - The other lines with a number were looked through (`rg` for `kill`, `process {`, `(process`, `holder()`): `unreachable` and `no answer in`
    ask `is_known` already; those in `src/jobs.rs` name processes of jobs, which the daemon has just found under that number.
  - Test in a PID namespace of its own: `a_number_from_another_container_is_not_named` now also covers `qrun daemon`, the job's own line and
    `wait`. Its first run on Linux found a wrong path in the job's line (`daemon/jobs/pueue.pid`), fixed since.
  - macOS, first full run: 262 passed, 2 failed, on a machine under heavy load from outside the queue. Neither test is about these lines, and
    both passed 6 of 6 rounds alone. Raised as `2026-12-29-two-mac-tests-fail-under-load.md`. That is the reason for the second full run.
  - Evidence, on the final code: `scripts/q run -g heavy -- gtimeout 600 cargo test` on macOS: 264 integration tests passed, 0 failed, 77 s
    (the first run under load: 395 s). The same on Linux (Ubuntu machine, `timeout 600 cargo test`): 269 passed, 0 failed, and the namespace
    test really ran there (`unshare` with its options works for that user). `cargo build`, `cargo clippy --all-targets -- -D warnings`
    (macOS and Linux) and `cargo fmt --check`: clean.
- 2026-12-29: review verdict: approve with changes. The points, all done:
  1. The ticket about the two Mac tests gave neither the command nor the code of the run.
  2. In the same ticket, three commands had ended before the one that hung, not two, and what that one had printed is not known.
  3. The advice for a job without a record read slowly for someone without containers. It is now `stop the daemon with kill (its process id
     is in FILE; if it was started in another container, the number counts only there)`, in `src/jobs.rs`, `src/cmd.rs`, tests and docs.
- 2026-12-29 (implementer): a correction to the entry above about the first run on macOS. It ran at `cd5bf5f`, and the implementer's own `cargo build`
  replaced `target/debug/qrun` about 17 s after it had begun. So the load is not the only thing that can have made the two tests fail. The
  new ticket says so now.
- 2026-12-29 (merger): closed and merged. No line that can be read in another container names the daemon's process number; it names the file that holds it.
  Review verdict: approve with changes, done in the branch. Checks on the two branches stacked and rebased onto main (top bdc8815): `cargo build`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check` and
  `cargo test --no-run`, each exit 0; `scripts/q run -g heavy -- gtimeout 600 cargo test` on macOS, exit 0 (task 1311, integration 264 passed). On Linux
  clippy, exit 0, and `timeout 600 cargo test`, exit 0 (task 1312, integration 269 passed, `a_number_from_another_container_is_not_named` among them).
