---
title: Report a cancelled queued task as cancelled with exit 130
status: in-progress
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

- [ ] `cancel` on a queued or stashed task saves a result file (`result` `cancelled`,
      `exit` 130, `log` null, no `.log` file) before it removes the task. If saving
      fails: one line, exit 125, the task is still queued.
- [ ] A `run` or `wait` blocked on that task prints `qrun: no output` and
      `qrun: task ID cancelled (exit 130), waited W, ran 0s, no log`, and exits 130.
      Integration test with a private group whose single slot is held by another job.
- [ ] If removing the task fails after the result was saved and the task is not running,
      the saved file is deleted and `cancel` prints one line and exits 125.
- [ ] A later `wait ID` on that id gives the same result line and exit 130.
- [ ] `log ID` on that id prints `qrun: no log for task ID`, exit 125, and does not
      return an older task's log.
- [ ] If the task has started running by the time `cancel` acts, it is killed and
      collected as a running task; `cancel` never prints "cancelled" while the task
      still runs.
- [ ] When `cancel` and a waiter both collect a killed running task, neither exits
      125 because the other got there first.
- [ ] A task that disappears from the daemon without a saved result still gives `task ID is gone`, exit 125.
- [ ] Each new test fails on the commit before the change; the log names the command
      that showed it.
- [ ] `README.md` lists exit 130 and the cancelled result line, also in the "For
      agents" block if it mentions exit codes; the "Not yet built" note is removed
      from `docs/features/cancel.md`.

## Notes

`docs/features/cancel.md` (all of it, "Details" included), `docs/architecture.md`
("Exit codes", "Task identity"). Check first what the wait loop
in `src/pueue.rs` does when the task is removed, and write what you find in the log.

## Log

- 2026-12-24: filed.
