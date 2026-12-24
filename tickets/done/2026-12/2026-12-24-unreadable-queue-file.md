---
title: Keep a queue file that cannot be read, and say what to do after a crash
status: done
milestone: 2. Hardened
priority: P1
area: daemon
created: 2026-12-24
raised-by: agent
owner: loop-implementer
branch: 2026-12-24-unreadable-queue-file
rejections: 1
---

## Problem

When the daemon cannot read `state.json` (damaged, or in the format of another pueue version), pueue
starts with an empty queue and overwrites the file. `status` then says `queue empty`, exit 0. Queued
jobs disappear without a word, which `docs/goals.md` lists under "Must never happen". Steps to see it,
with a private `QRUN_HOME`: queue two jobs, SIGKILL the daemon, `truncate -s 0
$QRUN_HOME/daemon/state.json`, run `qrun status`.

Two smaller faults of the start after a crash are in the last two criteria.

## Acceptance criteria

- [x] An unreadable `state.json` is renamed, not overwritten. The daemon starts with an empty queue, and
      the command that started it prints one line on stderr that names the kept file
      (`docs/features/daemon.md`, "After an upgrade"). Later commands print nothing about it.
- [x] A missing `state.json` is not an error and prints nothing.
- [x] The jobs that a dead daemon left running are ended in this case too, as today, and a new job gets
      an id that was never used.
- [x] When the daemon cannot tell whether a process group is a job of a daemon that died, the line says
      what to do: look at group N, then `kill -s KILL -- -N`, with `sudo` if needed. Today it says only
      "cannot tell whether process group N is a job of a daemon that died; no job starts before it is
      gone", while every command takes 3 s and exits 2.
- [x] A job that runs a setuid program which the user may end (seen with `top`) does not block the queue
      after a crash, because `cancel` can end it too. Or, if that cannot be told apart safely, a new
      decision record says so for setuid programs, as
      `docs/decisions/2026-12-24-end-jobs-of-a-dead-daemon.md` does for programs of another user.
- [x] Each behaviour has a test that fails on the commit before the change.
- [x] A job that was running when the daemon was killed is reported as killed (exit 137) also when the
      first start after that fails after `take_over`, with a test.

## Notes

- `docs/research/2026-12-24-pueue-faults-that-reach-qrun.md`, part 4. A user of pueue lost a queue this
  way between 3.x and 4.0.
- `take_over` in `src/jobs.rs` reads the same file before pueue does; `run` in `src/daemon.rs` calls it.
- The daemon tells the command that started it only through `daemon.log` (`last_error` in
  `src/daemon.rs`), and only when it fails.
- Reproduced in the review of `2026-12-24-queue-file-cannot-be-saved`: `kill -9` the daemon while a job
  runs, then let the next start fail after `take_over` (a directory in the place of `daemon/pueue.yml`).
  The start after that reports the job as `result unknown` (125); "After a crash" in
  `docs/features/daemon.md` says killed (137). Cause: `Left::settle` in `src/jobs.rs` does not write down
  jobs it knows were killed, and `pueue.pid` is already deleted. Fix: write `Killed` for them.

## Log

- 2026-12-24: split from `2026-12-24-daemon-upgrade.md` in the plan of milestone 2. The last two
  behaviours came there from the review of `2026-12-24-daemon-crash-overlap`.
- 2026-12-24: one more criterion from the review of `2026-12-24-queue-file-cannot-be-saved`.
- 2026-12-24 (implementer): done.
  - `src/jobs.rs`: `keep_unreadable` renames a `state.json` that pueue could not read, after `take_over` and
    before pueue starts. `settle` writes `Killed` for jobs known to be killed. The lines about a process group
    that is in the way say what to do. On macOS the start of a process that `proc_pidinfo` hides but that
    qrun may signal is read with `sysctl`; the rule for what may be ended is unchanged.
  - `src/daemon.rs`: the daemon logs `qrun note: ...`, and the command that started it prints that.
  - Decision: `docs/decisions/2026-12-24-setuid-programs-and-the-kept-queue-file.md`.
  - The new tests were run on the old code (`main` at a24758a) and on the new one, by
    `scripts/q run -g heavy`. These failed before, each for its own reason, and pass now:
    `a_queue_file_that_cannot_be_read_is_kept_and_named_once`,
    `a_kept_queue_file_is_named_although_the_daemon_fails`,
    `a_job_is_killed_also_when_the_start_after_the_crash_fails` (125 before),
    `a_group_that_may_be_a_job_is_named_with_what_to_do`,
    `a_setuid_program_that_we_may_end_does_not_hold_up_the_next_daemon` (macOS only, exit 2 before).
  - `a_missing_queue_file_is_not_an_error` cannot fail for its own reason on the old code: a missing file was
    no error there either. It guards the new code. That a dead daemon's jobs are ended and that ids go on
    was so before too, and is checked in the first test above.
  - The `kill` built into dash (`sh` on Debian) refuses `kill -KILL -- -N` with "Illegal number: -". The
    line had that form until the review; see below.
  - Not run on Linux.
- 2026-12-24 (implementer): checks, rebased onto `main` at 6a194b4. `cargo build`, `cargo clippy --all-targets
  -- -D warnings` and `cargo fmt --check`: no findings. `scripts/q run -g heavy -- cargo test`: first run 139
  passed and 2 failed, because a new test had the same `QRUN_HOME` as an older one (both `unread`); with
  another name all pass, exit 0. Older pairs like it: `2026-12-24-tests-that-share-a-home.md`.
- 2026-12-24 (implementer): the review rejected the branch for one reason: the printed `kill -KILL -- -N` fails
  in Debian's `sh` (dash), so the queue stays blocked. Dealt with:
  - The line and `docs/features/daemon.md` now say `kill -s KILL -- -N`. The orchestrator corrected criterion 4
    to that form; its wording is changed here. On the Mac, `/bin/dash -c` with the old form on a group of its
    own: "Illegal number: -", exit 2, group alive; with the new form: exit 0, group ended.
  - `a_group_that_may_be_a_job_is_named_with_what_to_do` runs the printed command through `sh -c`. `sh` is
    bash on the Mac, so only a run on Debian or Ubuntu would catch the old form.
  - `docs/features/daemon.md` says what to do on Linux without `pgrep`. That `grep` was tried on the Mac on
    made-up `status` files, not on Linux.
  - Also from the review: if the unreadable file cannot be renamed, the error names it. Tried with an
    immutable `state.json` in a private `QRUN_HOME`: `cannot rename the unreadable .../state.json: Operation
    not permitted`, exit 2. No test.
  - `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check`, `cargo build`: no findings.
    `scripts/q run -g heavy -- cargo test`: 141 and 4 passed, exit 0. After that only this log changed, and
    the branch was rebased onto `main` at 3b4281b, which brought documents and tickets only.
- 2026-12-24 (merger): approved by review and merged. Changed: a queue file that cannot be read is kept and not
  overwritten, and qrun says what to do after a crash. After rebasing onto `main`: `cargo build`,
  `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check` and `cargo run -- status` exit 0;
  `scripts/q run -g heavy -- cargo test` (task 261) exits 0, 145 + 4 tests passed.
