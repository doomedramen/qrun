---
title: Do not say "not queued" of a job that started while its removal was refused
status: done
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

- [x] After a refused removal the command looks at the task again. One that has started, or has ended, counts as
      queued: its id is printed and the command goes on as usual. No order of events gives `not queued` for a job
      that has run or will run.
- [x] A test holds the command between the look and the removal until the job has started. It does not depend on
      timing, and it fails on the commit before the change.
- [x] A new decision record corrects the claim about the 10 seconds, and `docs/features/daemon.md` agrees with it.
- [x] The test in point 2 unblocks the queue before the crash. It still fails on the code before
      `2026-12-24-cancel-while-queue-cannot-be-saved`.

## Notes

- `2026-12-25-cancel-says-cancelled-of-a-job-that-ran.md` is about the same moment in `cancel`: pueue removes
  finished tasks too. A look at the task after the removal may serve both.

## Log

- 2026-12-25: filed from the review of `2026-12-24-cancel-while-queue-cannot-be-saved`.
- 2026-12-25: `take_back` in `src/cmd.rs` replaces `started_though_refused`. It looks again after every removal. A task
  that has started or ended counts as queued. One that is gone is `not queued` only if the time until which it
  was held is not over (`held_until` in `src/pueue.rs`) and the queue file does not keep it. A removal without an
  answer is repeated. What cannot be known is said so: `qrun: the job may have run, or may run later ...`, exit 125.
  [Decision](../../docs/decisions/2026-12-25-not-queued-only-when-certain.md), which lists what is left.
- 2026-12-25: five new tests. `a_job_whose_removal_is_refused_counts_as_queued` holds the removal until the job has
  started. The others: the job started, or ended, while the command was stopped before the removal; the removal
  got no answer; the daemon was lost. All five fail with `src/` from before this ticket
  (`cargo test --test integration -- before_its_removal whose_removal_is_refused removal_without_an_answer
  lost_with_the_daemon`: 0 passed, 5 failed) and pass with the new one.
- 2026-12-25: `a_cancel_that_the_queue_cannot_save_leaves_the_task_queued` unblocks the queue before the crash. With
  `src/` of 1e9217e, before the cancel ticket, it fails: `qrun: cancelled task 1`, 1 runs.
- 2026-12-25: checks after the rebase onto cab9170: `cargo build`, `cargo clippy --all-targets -- -D warnings` and
  `cargo fmt --check` pass. `scripts/q run -g heavy -- cargo test`: exit 0, 167 integration tests, no failure (task
  437). The same on Linux in the machine `qrun-linux`: exit 0, 161 integration tests, no failure (task 438).
- 2026-12-25: filed 2026-12-25-attach-to-a-job-that-was-never-saved.md.
- 2026-12-25: merged and closed. `run` and `submit` say `not queued` only of a job that has certainly not run and will
  not; otherwise the job counts as queued, or they say that it may have run. Review: approved with changes, follow-ups
  filed as 2026-12-25-unsaved-job-when-the-daemon-stays-away.md. Checks after the rebase onto a1a71e9:
  `cargo build`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check`, `cargo run -- status` exit 0;
  `scripts/q run -g heavy -- cargo test` exit 0, 167 integration tests, no failure (task 447).
