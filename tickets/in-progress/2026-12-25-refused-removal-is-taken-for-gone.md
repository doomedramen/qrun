---
title: Do not say "not queued" of a job that started while its removal was refused
status: in-progress
milestone: 2. Hardened
priority: P1
area: queue
created: 2026-12-25
raised-by: agent
owner: loop-implementer
branch: 2026-12-25-refused-removal-is-taken-for-gone
rejections: 0
blocked-by: 2026-12-24-cancel-while-queue-cannot-be-saved.md
---

## Problem

Both points are from the review of `2026-12-24-cancel-while-queue-cannot-be-saved`.

1. `started_though_refused` in `src/cmd.rs` takes a refused removal for "the task is gone" (`_ => Ok(false)`).
   The daemon also refuses to remove a task that has started. Reproduced: a `submit` whose queue file could not be
   saved was stopped for 12 s between its look at the task and the removal. It printed `not queued`, exit 125,
   while the job ran. The code before that ticket ran nothing in the same trial. This breaks "The job never runs"
   in `docs/features/daemon.md`.
   The record `docs/decisions/2026-12-25-cancel-has-the-queue-saved-first.md` says "10 seconds ... at most". That
   is wrong too: each request can wait 5 s twice, once for the version and once for the answer.
2. The test `a_cancel_that_the_queue_cannot_save_leaves_the_task_queued` calls `e.crash()` before
   `drop(blocked)`. In a script with the same steps, a gap of 0.3 s or more between the two let the waiting `run`
   start a daemon that cannot save, and exit 2 instead of 5. A busy machine can do that.

## Acceptance criteria

- [ ] After a refused removal the command looks at the task again. One that has started, or has ended, counts as
      queued: its id is printed and the command goes on as usual. No order of events gives `not queued` for a job
      that has run or will run.
- [ ] A test holds the command between the look and the removal until the job has started. It does not depend on
      timing, and it fails on the commit before the change.
- [ ] A new decision record corrects the claim about the 10 seconds, and `docs/features/daemon.md` agrees with it.
- [ ] The test in point 2 unblocks the queue before the crash. It still fails on the code before
      `2026-12-24-cancel-while-queue-cannot-be-saved`.

## Notes

- `2026-12-25-cancel-says-cancelled-of-a-job-that-ran.md` is about the same moment in `cancel`: pueue removes
  finished tasks too. A look at the task after the removal may serve both.

## Log

- 2026-12-25: filed from the review of `2026-12-24-cancel-while-queue-cannot-be-saved`.
