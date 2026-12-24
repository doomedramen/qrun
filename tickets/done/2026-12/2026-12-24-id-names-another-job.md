---
title: Never let wait, log or cancel act on another job that was given the same id
status: done
milestone: 1. Agreed behaviour
priority: P1
area: queue
created: 2026-12-24
raised-by: agent
owner: loop-implementer
branch: 2026-12-24-id-names-another-job
rejections: 0
blocked-by: 2026-12-24-report-cancelled-queued-task.md, 2026-12-24-saved-result-line.md
---

## Problem

pueue gives a new task the highest id it holds plus 1, and qrun removes a task once it is
collected. After the newest task is collected, the next job gets its id. `wait ID`, `log ID`
and `cancel ID` take whatever live task has that number. So an agent can get the exit code of
another agent's job, or kill it ("Must never happen" in `docs/goals.md`: wrong exit code,
lost job). `run` is not affected.

Steps to see it, with an empty queue and a private `QRUN_HOME`:

1. `qrun submit -- true` prints `0`, and `qrun wait 0` exits 0.
2. `qrun submit -- sh -c 'sleep 3; exit 9'` (another agent) prints `0` as well.
3. The first agent's `qrun wait 0` now exits 9. `qrun cancel 0` in its place kills the other
   agent's job.

The line of `2026-12-24-saved-result-line.md` does not cover this: it is printed for a saved
result only, and here the task is live.

## Acceptance criteria

- [x] An id that `submit` or `run` has printed never comes to mean another job, for as long
      as the saved result of the first is kept (7 days): not after it was collected, by
      whomever, not after it was cancelled while queued, and not after a restart of the
      daemon.
- [x] After the steps above, the first agent's `wait` gives its own job's result, `log` its own
      job's log, and `cancel` leaves the other job alone.
- [x] The same when the first job was collected by a `run` that dedupe had attached to it,
      before the first `wait`.
- [x] If what qrun remembers for this is deleted (a cleared cache), no job is lost, and the
      next id is not that of a live task.
- [x] Each behaviour has a test that fails on the commit before the change.
- [x] The docs that say ids are reused are put right: `docs/architecture.md` ("Task
      identity"), `docs/features/log.md`, `docs/features/submit-wait.md`,
      `docs/features/status.md`.

## Notes

- `docs/research/2026-12-24-one-id-two-jobs.md`, part 1, has the runs and two ways to fix it,
  neither tried. The one that covers every case is a number of qrun's own, from a counter that
  only goes up, carried in the task's label. Record the choice in `docs/decisions/`.
- The "saved result" line stays: the human chose it.

## Log

- 2026-12-24: filed from the research turn on races and identity. Known since the spec
  research (edge case 3) without a ticket.
- 2026-12-24: the human moved it into milestone 1
  (`docs/decisions/2026-12-24-own-job-numbers-in-milestone-1.md`).
- 2026-12-24: built. The id is now a number of qrun's own, carried in the task's label and counted
  up in `last-id` in the daemon's directory
  (`docs/decisions/2026-12-24-task-numbers-from-a-counter.md`, to review). Code: `next_id` and
  `queue` in `src/cmd.rs`, `Task::id` in `src/pueue.rs`; `src/daemon.rs` is untouched.
  - Fails before, passes after: the new tests `wait_log_and_cancel_leave_a_later_job_alone`,
    `a_job_that_an_attached_run_collected_keeps_its_id`,
    `ids_go_on_after_a_cancel_and_a_restart_of_the_daemon`,
    `a_deleted_memory_of_ids_loses_no_job_and_gives_no_id_twice`,
    `every_task_has_an_id_and_saved_files_of_its_own`. With `src/` of `main` (31fe5bd),
    `agentq run -g heavy -- cargo test --test integration -- ...` gave 0 passed, 6 failed (the sixth
    is `every_command_starts_the_daemon`, which now expects the second id to be 1).
  - Tests that relied on ids coming back were changed: `tasks_with_the_same_id_do_not_share_saved_files`
    became `every_task_has_an_id_and_saved_files_of_its_own`,
    `a_reused_id_gives_neither_an_older_log_nor_an_older_cancel` became
    `a_task_that_disappears_is_not_reported_as_cancelled`, and the end of
    `saved_results_do_not_depend_on_the_time_zone` now looks at one job from both zones. The order of
    saved names is still covered by the unit test in `src/cmd.rs`.
  - Checks: `cargo build` ok; `cargo clippy --all-targets -- -D warnings && cargo fmt --check` ok;
    `agentq run -g heavy -- cargo test` exit 0, 68 integration tests passed. The steps of this
    ticket by hand, with a private `QRUN_HOME`: the ids are 0 and 1, the second `wait 0` exits 0,
    `cancel 0` says `no task 0` (exit 125), and `wait 1` exits 9.
- 2026-12-24: merged. Every task gets a number of qrun's own that is never used again. Review verdict: approve with changes; the three follow-ups are criteria added to 2026-12-24-submit-prints-queued-note.md. The reviewer took the runs that fail before the change from the implementer's log; a probe of their own (5 rounds of 18 callers at once) gave 90 unique ids and every caller its own result. After rebase on `main`: `cargo build` ok; `scripts/q run -g heavy -- cargo test` exit 0, 68 and 6 passed, `qrun: task 0 ok (exit 0), waited 0.1s, ran 25s`; `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check` exit 0.
