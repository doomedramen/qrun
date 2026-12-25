---
title: Name a test for every statement about the commands
status: in-progress
milestone: 2. Hardened
priority: P2
area: tests
created: 2026-12-24
raised-by: agent
owner: loop-implementer
branch: 2026-12-24-tests-for-the-commands
rejections: 0
blocked-by: 2026-12-24-closed-pipe-exit-code.md, 2026-12-24-long-lines-unbounded-output.md, 2026-12-24-job-that-calls-qrun-hangs.md, 2026-12-24-job-that-never-started.md, 2026-12-24-small-cli-faults.md, 2026-12-24-uncollected-tasks-stay-for-ever.md, 2026-12-24-first-status-shows-no-queue.md, 2026-12-24-notes-of-run-and-submit.md, 2026-12-24-what-run-refuses-and-prints.md, 2026-12-24-cancel-while-queue-cannot-be-saved.md, 2026-12-25-refused-removal-is-taken-for-gone.md, 2026-12-25-cancel-says-cancelled-of-a-job-that-ran.md, 2026-12-25-unsaved-job-when-the-daemon-stays-away.md
---

## Problem

The milestone asks that every statement of behaviour in `docs/features/` is covered by a named test, and
that the cases of the research audit cannot produce anything on the "Must never happen" list. There are
about 75 integration tests, but nobody has compared them with the docs one by one. "Works when" names
some tests in `run.md`, `submit-wait.md`, `cancel.md` and `log.md`, and is missing in `status.md` and
`groups.md`.

## Acceptance criteria

- [ ] `run.md`, `submit-wait.md`, `status.md`, `log.md`, `cancel.md` and `groups.md` in `docs/features/`
      each end with "Works when" in the form that `docs/README.md` ("Writing a doc") describes. Every
      statement was looked at, and the test named for it fails if the statement is made false.
- [ ] Statements without a test get one. The log lists the tests that were added.
- [ ] A statement that turns out to be untrue is repaired in the code if that is small. Otherwise it is a
      new ticket, `P1` if it is on the "Must never happen" list.
- [ ] A test in `tests/` fails when a "Works when" section names a test that does not exist, or when a
      feature doc has no such section. `daemon.md` is left out of the second check until
      `2026-12-24-tests-for-the-daemon.md` adds its section.
- [ ] The log has a table of the 14 edge cases in `docs/research/2026-12-24-spec-research.md`: for each the
      test that shows it is gone, or why it cannot happen any more. Case 5 (dedupe ignores the
      environment) stays so: the human chose a clearer note instead
      (`docs/decisions/2026-12-24-review-pack-recommendations.md`, 2).
- [ ] A test ends `run` with a signal while its job is queued, and another while it runs. The job runs
      once, and the same command attaches to it and gets its result.
- [ ] The whole suite still takes less than 5 minutes in the queue (`.loop/local.md`). The log gives the
      time.
- [ ] `>> /dev/stderr`, described in `docs/features/log.md`, has a test. In the table of
      `docs/decisions/2026-12-24-a-job-can-empty-its-own-log-on-linux.md`, the `tee` row reads `oops`, 3888 NUL
      bytes, `oops`, `last`.
- [ ] A test cancels a job with a child that ignores SIGTERM (`trap '' TERM`), and the next job of the group sees that
      nothing of it is left. It fails when pueue's `kill` sends SIGTERM.
- [ ] `docs/features/groups.md` says in which order the jobs of a group start: as they were queued. A test shows it also
      when a task with a lower id in pueue was collected before the last one was queued.
- [ ] `run_and_wait_return_within_a_second_of_the_end` fails with a daemon that looks for ended jobs only every
      1500 ms. Now it passes, because its job always ends at the same point between two looks.

## Notes

- "Under Gemini CLI" in `run.md` and `status.md` is built in milestone 3 and is left out here.
- `docs/goals.md`, "Quality bar", says when a unit test is enough.
- One test may cover several statements. Do not write one per sentence where an existing test already
  fails for it.

## Log

- 2026-12-24: filed in the plan of milestone 2. It comes after the tickets that change these docs.
- 2026-12-24: waits for the two tickets on the notes that the human chose; case 5 is answered.
- 2026-12-24: criterion on `>> /dev/stderr` added from the review of `2026-12-24-linux-dev-stderr-empties-log`.
- 2026-12-24: from the review of `2026-12-24-small-cli-faults`: in `tests/integration.rs` the comment "A call
  answered with the one line..." sits on `status_has_one_line_for_a_command_with_newlines` (near line 1154) and
  belongs to `status_prints_the_table_again_after_five_minutes`; move it. No doc names the new tests for `status`
  and `QRUN_CONFIG`; name them in "Works when".
- 2026-12-25: three criteria added from the research turn on the pueue boundary
  (`docs/research/2026-12-25-what-breaks-if-pueue-changes.md`), which also says how to change pueue for a trial.
