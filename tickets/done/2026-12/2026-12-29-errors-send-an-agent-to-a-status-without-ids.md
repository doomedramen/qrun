---
title: Name status --json in the errors that say where a job may still show up
status: done
milestone: 3. Released
priority: P3
area: cli
created: 2026-12-29
raised-by: agent
owner: loop-implementer
branch: 2026-12-29-error-lines-that-do-not-name-the-cure
rejections: 0
---

## Problem

Three errors in `src/cmd.rs` send the reader to plain `status` to find a job that may run later:

- `may_have_run`: `qrun: the job may have run, or may run later (then qrun status shows it): ...`
- `cancel`: `qrun: task 12 may have run, or may run later (then qrun status shows it): it is gone, ...`
- `cancel`: `... if it ends before it can, the task is queued again and runs (qrun status shows it)`

If another caller has printed the table since the job came back, and less than 5 minutes ago, an agent gets the one line with counts and no
ids (`docs/features/status.md`, "A repeated check"). It then cannot tell whether its job is there. The block for agents had the same
fault (`2026-12-28-block-looks-for-jobs-in-a-status-without-ids.md`). Found by reading the messages, not seen in a trial. All three errors are rare.

## Acceptance criteria

- [x] The three errors lead an agent to the ids whatever another caller did before, for example `(then qrun status --json shows it)`, or the log
      says why they stay.
- [x] `docs/features/cancel.md`, which quotes two of them, says the same.
- [x] When `status` prints its one line does not change.

## Notes

- At a terminal, a person always gets the table from plain `status`, which is easier to read than `--json`.

## Log

- 2026-12-29: filed by the implementer of the ticket about the block.
- 2026-12-30: done. All three say `qrun status --json shows it`. `status` itself is not changed. With the old lines
  `a_removal_that_comes_too_late_is_not_called_a_cancel`, `a_refused_job_may_have_run_if_no_daemon_can_be_started`,
  `a_refused_job_that_is_lost_with_the_daemon_may_have_run` and `a_cancel_that_was_not_saved_says_that_the_job_may_run` fail.
  Checks for the three tickets of this branch together, on the final code: `scripts/q run -g qrun-mac -- gtimeout 600 cargo test` on macOS, exit 0, ran 1m48s
  (299 tests in `tests/integration.rs`, 185 in `src`); `cargo build`, `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check` pass, a few seconds each.
- 2026-12-31: closed by the merger. Five rare errors name what is wrong and what to do, errors about a job that may still show up name `status --json`, and `--help` says what `ID`, `CMD` and `--json` are. The checks of the stack are in the log of the first ticket closed today, and here: 1e0c3b9, macOS 539 and Linux 547 passed, 0 failed. Review: approved.
