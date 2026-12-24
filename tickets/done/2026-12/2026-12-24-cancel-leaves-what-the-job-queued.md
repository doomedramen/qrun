---
title: Do not let a cancelled job's own jobs go on without a word
status: done
milestone: 2. Hardened
priority: P2
area: cli
created: 2026-12-24
raised-by: agent
owner: loop-implementer
branch: 2026-12-24-cancel-leaves-what-the-job-queued
rejections: 0
---

## Problem

`qrun cancel ID` ends a job, but not a job that it queued with `qrun run` in another group and was waiting
for. That one runs on, or starts later if it was still queued, holds its group, and nothing says so.
`docs/features/cancel.md` does not mention it.

It can give an agent a wrong result. An agent queues a script, sees a mistake, cancels, edits its code and
queues the script again. The inner `run` attaches to the inner job of the cancelled one, and reports the
result from before the edit, exit 0. The "attached" note is in the output of the outer job, where it is
easily missed or cut.

Steps to see it, with a `QRUN_HOME` of your own. `build.sh`: `v=$(cat version); sleep 6; echo "tested $v"`.
`suite.sh`: `qrun run -g gpu -- ./build.sh`.

1. `echo old > version; qrun submit -- ./suite.sh`, and after a second `qrun cancel` with the id it printed.
2. `echo new > version; qrun run -- ./suite.sh` prints `tested old`.

## Acceptance criteria

- [x] What `cancel` does about such jobs is decided by the procedure in `docs/decisions/README.md` and
      written in `docs/features/cancel.md`. At the least, `cancel` names each unfinished job that the
      cancelled one was waiting for, with the command that cancels it.
- [x] After step 1 the agent knows from the output of `cancel` alone that `build.sh` still runs, or it no
      longer does.
- [x] A job that the cancelled one handed over with `submit` and did not wait for goes on.
- [x] No job that somebody else waits for is ended without being asked for: qrun cannot see a `run` or
      `wait` at a terminal that has attached to it.
- [x] The doc says what happens to such jobs when the outer job is killed in a crash of the daemon.
- [x] Tests cover an inner job that runs, one that is queued, and one from `submit`. Those for the first two
      fail on the commit before the change.

## Notes

- `docs/research/2026-12-24-jobs-that-call-qrun.md`, part 1, has the runs.
- While a `run` or `wait` goes on inside a job, `waits/JOB-TASK-PID` holds both ids (`src/deadlock.rs`;
  `docs/architecture.md`, "Inside a job"). It has to be read before the job is killed.
- Naming the jobs is the smaller step and ends nothing by a guess. The inner job can have waits of its own.
- `2026-12-24-notes-of-run-and-submit.md` improves the "attached" note, which helps here only if it is seen.

## Log

- 2026-12-24: filed from the research turn on jobs that call qrun.
- 2026-12-24: done. `cancel` prints one line for each unfinished job that the cancelled one waited for, and
  ends none of them ([decision](../../docs/decisions/2026-12-24-cancel-names-the-jobs-left.md)). It reads
  `waits/` under the lock that it holds until the job is killed. Docs: `cancel.md`, `architecture.md`.
  - The steps of the ticket, by hand with a private `QRUN_HOME`: `cancel 0` printed `qrun: cancelled task 0` and
    `qrun: task 1, which it waited for, is still running (qrun cancel 1 ends it): ./build.sh`. After
    `cancel 1` the second run printed `tested new`.
  - `cargo test --test integration -- cancel_names cancel_does a_crash_ends` with `src/` of `2b819ea`: the
    two `cancel_names_...` tests fail, because the lines are missing; the other two pass. With the change all
    four pass.
  - After the rebase onto `c55b2bb`: `cargo build` ok; `scripts/q run -g heavy -- cargo test` exit 0 (129
    integration tests); `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check` ok. macOS only, not
    run on Linux.
- 2026-12-24: merged, done. `cancel` names the unfinished jobs that the cancelled one waited for. After the rebase: `cargo build`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check`, `cargo run -- status` exit 0; `scripts/q run -g heavy -- cargo test` exit 0 (135 and 4 passed). Review: approve with changes, the changes are follow-ups, added to `2026-12-24-cancel-while-queue-cannot-be-saved`.
