---
title: Report a cancelled queued task as cancelled with exit 130
status: done
milestone: 1. Agreed behaviour
priority: P1
area: queue
created: 2026-12-24
raised-by: agent
owner: loop-implementer
branch: 2026-12-24-report-cancelled-queued-task
rejections: 0
blocked-by: 2026-12-24-typed-pueue-client.md
---

## Problem

When a task is cancelled while queued, a `run` or `wait` blocked on it fails with
`qrun: task ID is gone (cancelled or already removed?)`, exit 125, as if qrun had
broken. `docs/features/cancel.md` now requires a normal report that says `cancelled`,
exit 130. Today `cmd::cancel` in `src/cmd.rs` removes a queued task and saves nothing,
and `read_meta` / `saved_result` need a `.log` file to exist.

## Acceptance criteria

- [x] `cancel` on a queued or stashed task saves a result file (`result` `cancelled`,
      `exit` 130, `log` null, no `.log` file) before it removes the task. If saving
      fails: one line, exit 125, the task is still queued.
- [x] A `run` or `wait` blocked on that task prints `qrun: no output` and
      `qrun: task ID cancelled (exit 130), waited W, ran 0s, no log`, and exits 130.
      Integration test with a private group whose single slot is held by another job.
- [x] If removing the task fails after the result was saved and the task is not running,
      the saved file is deleted and `cancel` prints one line and exits 125.
- [x] A later `wait ID` on that id gives the same result line and exit 130.
- [x] `log ID` on that id prints `qrun: no log for task ID`, exit 125, and does not
      return an older task's log.
- [x] If the task has started running by the time `cancel` acts, it is killed and
      collected as a running task; `cancel` never prints "cancelled" while the task
      still runs.
- [x] When `cancel` and a waiter both collect a killed running task, neither exits
      125 because the other got there first.
- [x] A task that disappears from the daemon without a saved result still gives `task ID is gone`, exit 125.
- [x] Each new test fails on the commit before the change; the log names the command
      that showed it.
- [x] `README.md` lists exit 130 and the cancelled result line, also in the "For
      agents" block if it mentions exit codes; the "Not yet built" note is removed
      from `docs/features/cancel.md`.

## Notes

`docs/features/cancel.md` (all of it, "Details" included), `docs/architecture.md`
("Exit codes", "Task identity"). Check first what the wait loop
in `src/pueue.rs` does when the task is removed, and write what you find in the log.

## Log

- 2026-12-24: filed.
- 2026-12-24: implementer. What the wait loop did before: `wait_for` (now in `src/cmd.rs`, not
  `src/pueue.rs`) asks for all tasks every 250 ms. When the id is absent, or has another
  `created_at`, it calls `saved_result`, which wanted a `.log` file. `cancel` removed a queued
  task without saving anything, so the answer was `task ID is gone`, exit 125. The loop itself
  did not need a change: the result only has to be saved before the task is removed.
- 2026-12-24: implementer. Changed `src/cmd.rs`:
  - `cancel` works under the lock (`stop`), so no waiter collects the task between its look and
    its request. It saves the result through `save_result`, which `finalize` uses too, then
    removes the task. When the daemon refuses a removal or a kill, it looks again: a task that
    has started is killed, one that has ended is collected, one in the same state is an error.
    A saved "cancelled" is deleted as soon as the task is seen to be still there.
  - `log` in a result may be null. `log ID` and `wait ID` look for the newest `.log` or `.json`.
  - Found on the way: `log ID` on a queued task leaves an empty `.log`. The cancel deletes it.
  - Decision: `docs/decisions/2026-12-24-cancelled-result-of-lost-daemon.md`.
  - File names still hold whole seconds and `created_at` is not compared; that is
    `2026-12-24-saved-result-line.md`. The tests pause over a second where it matters.
- 2026-12-24: implementer. Evidence:
  - `cargo build`, `cargo clippy --all-targets -- -D warnings && cargo fmt --check`: pass.
  - `agentq run -g heavy -- cargo test`: exit 0, 42 integration tests passed, among them 7 new.
    An earlier run had 2 failures, both mistakes in the new tests themselves (a quote in a
    script, a state file read before the daemon had started), fixed since.
  - Each new test fails before the change: with `git show main:src/cmd.rs > src/cmd.rs`,
    `agentq run -g heavy -- cargo test --test integration -- cancel starts_while reused stashed`
    gave exit 101, 0 passed, 7 failed.
  - The two races are not left to chance: the test puts a relay on the daemon's socket that lets
    the task start (or end) after `cancel` has looked and before its request arrives.
- 2026-12-24: merged and closed. A cancelled queued or stashed task is saved and reported as
  cancelled, exit 130 (`src/cmd.rs`). After rebasing on `main` (both sides' tests kept in
  `tests/integration.rs`): `cargo build`, `agentq run -g heavy -- cargo test` (27 unit, 49
  integration tests) and `cargo clippy --all-targets -- -D warnings && cargo fmt --check` all
  exit 0. Review verdict: approve, no follow-ups. The path where the daemon is lost in the
  middle of a cancel was checked by reading only; no test covers it.
