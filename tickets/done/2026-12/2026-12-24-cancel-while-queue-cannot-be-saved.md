---
title: Do not say "cancelled" when the daemon could not save that
status: done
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

- [x] After `cancel` of a queued task has printed `cancelled` and exited with 0, the task does not run, also
      when the queue could not be saved and the daemon was killed after that. If that cannot be promised,
      `cancel` says so in one line, exit 125.
- [x] `docs/features/cancel.md` says what happens.
- [x] A test that fails on the commit before the change.
- [x] A command that dies in `started_though_refused` between `stash` and `remove` leaves no stashed task
      that the same command, run later, attaches to and waits for without end.
- [x] When the log of the killed job cannot be saved, `cancel` still names the jobs left behind before it
      exits 125.
- [x] When the daemon is lost for good just after `cancelled task ID` was printed, `cancel` still exits 0;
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
- 2026-12-25 (implementer): done on the branch. Every case could be provoked, none was ruled out.
  - The new tests on the old code (task 411, exit 101): all five fail. `cancelled task 1` was printed, exit 0, and
    the job ran after the crash; `cancel` named no job left when the log could not be saved; it ended with exit 2
    after `cancelled task 0`; and the command that attached to the stashed job waited without end.
  - `cancel` has the daemon save its queue before it removes a queued task (`Client::save`: a removal of no task).
    If that fails, the task stays queued, exit 125. If only the removal is not saved, `cancel` says that the job
    may run, exit 125, and deletes the result, so that no later `wait` says `cancelled`.
  - `started_though_refused` stashes for 10 seconds instead of for ever. The daemon then queues the job itself.
  - [Decision](../../docs/decisions/2026-12-25-cancel-has-the-queue-saved-first.md), with why the next daemon is not
    asked to remove such tasks: an older qrun may start it.
  - Tests: `a_cancel_that_the_queue_cannot_save_leaves_the_task_queued`,
    `a_cancel_that_was_not_saved_says_that_the_job_may_run`,
    `a_command_that_dies_while_it_takes_a_job_back_leaves_none_that_never_starts`,
    `a_cancel_that_cannot_save_the_log_names_the_jobs_left`,
    `a_cancel_that_loses_the_daemon_at_its_end_has_still_cancelled`.
  - `scripts/q run -g heavy -- cargo test` on macOS: exit 0 (task 419; 81 unit, 162 integration, 4 `q`). The same
    in `qrun-linux`: exit 0 (task 420). A first run on macOS (task 415) failed in
    `a_limit_that_cannot_be_set_is_one_line_and_queues_nothing`: the changed test helper `before_request` ran its
    hook under a lock. Fixed in the helper. `cargo build`, `cargo clippy --all-targets -- -D warnings` and
    `cargo fmt --check` pass.
  - Not tried: a daemon and a command of different versions side by side (a safety check refused the trial). By
    reading: both requests are ones that the pinned pueue already has, and the older qrun runs the same pueue.
  - For whoever merges after `2026-12-24-cancelled-job-goes-on`: only the test helper conflicts. Its
    `before_later_request(kind, 1, hook)` is `before_last_request(&[kind, kind], hook)` here.
  - Found on the way, provoked on the old and the new code, and filed:
    `2026-12-25-cancel-says-cancelled-of-a-job-that-ran.md`.
- 2026-12-25 (merger): closed. Review verdict: approved with changes; the follow-ups are in
  `2026-12-25-refused-removal-is-taken-for-gone.md`. What changed: `cancel` has the queue saved before it removes
  a queued task and says so when it cannot; see the implementer's entry. After the rebase onto `main`:
  `cargo build`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check` and `cargo run -- status` exit 0;
  `scripts/q run -g heavy -- cargo test` exit 0 (task 428; 162 integration tests passed).
