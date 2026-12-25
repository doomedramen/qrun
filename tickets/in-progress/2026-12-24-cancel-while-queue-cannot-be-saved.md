---
title: Do not say "cancelled" when the daemon could not save that
status: in-progress
milestone: 2. Hardened
priority: P2
area: queue
created: 2026-12-24
raised-by: agent
owner: loop-implementer
branch: 2026-12-24-cancel-while-queue-cannot-be-saved
rejections: 0
---

## Problem

Read in the code, not provoked. pueue removes a task from its queue in memory first and saves second
(`remove.rs` in the crate `pueue`). If it cannot save, `stop` in `src/cmd.rs` gets a refusal, looks again,
finds the task gone, and `cancel` prints `cancelled`. If the daemon ends before it could save, the queue
file still has the task, and the next daemon runs a job that was reported as cancelled.

## Acceptance criteria

- [ ] After `cancel` of a queued task has printed `cancelled` and exited with 0, the task does not run, also
      when the queue could not be saved and the daemon was killed after that. If that cannot be promised,
      `cancel` says so in one line, exit 125.
- [ ] `docs/features/cancel.md` says what happens.
- [ ] A test that fails on the commit before the change.
- [ ] A command that dies in `started_though_refused` between `stash` and `remove` leaves no stashed task
      that the same command, run later, attaches to and waits for without end.
- [ ] When the log of the killed job cannot be saved, `cancel` still names the jobs left behind before it
      exits 125.
- [ ] When the daemon is lost for good just after `cancelled task ID` was printed, `cancel` still exits 0;
      the line about jobs left is dropped or replaced by a note.

## Notes

- `docs/features/daemon.md`, "When the queue cannot be saved". `Env::block_queue` and `Env::crash` in
  `tests/integration.rs` provoke it.
- The saved result `cancelled` is there. A daemon or a command that finds a queued task with one could
  remove the task.
- Read in the code in the review of `2026-12-24-queue-file-cannot-be-saved`, not provoked:
  `started_though_refused` is in `src/cmd.rs`.
- From the review of `2026-12-24-cancel-leaves-what-the-job-queued`, reproduced: with `logs/` read-only (a
  full disk should do the same), `wait_for(...)?` in `cancel` (`src/cmd.rs`) returns exit 125 before the
  jobs left are named. A repeated `cancel` prints only `cancelled task ID`, because the waits are gone,
  while the inner job runs on.
- From the same review, by reading only: if the daemon is lost for good after `cancelled task ID`, the new
  question for the status makes a successful `cancel` exit non-zero.

## Log

- 2026-12-24: filed while working on 2026-12-24-queue-file-cannot-be-saved.md.
- 2026-12-24: one more criterion from the review of `2026-12-24-queue-file-cannot-be-saved`.
- 2026-12-24: two more criteria from the review of `2026-12-24-cancel-leaves-what-the-job-queued`.
