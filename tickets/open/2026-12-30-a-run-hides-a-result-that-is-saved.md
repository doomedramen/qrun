---
title: Let run print the saved result when the daemon goes away after the end of the job
status: open
milestone: 4. After the release
priority: P3
area: cli
created: 2026-12-30
raised-by: agent
owner: unassigned
branch:
rejections: 0
---

## Problem

When the daemon goes away while a finished task is removed from it, or while another `wait` has collected the task, and no daemon can be started, the result is
saved already. `wait` then prints it, with the exit code of the job (`saved_without_daemon` in `src/cmd.rs`). `run` does not look: it ends
with the error of the daemon, `...; task 12 has ended, so do not run its command again: qrun wait 12 prints its result`, and the caller needs a second command. Rare. Seen in the test
`a_run_that_gives_up_after_the_end_of_its_job_says_that_it_has_ended`, which kills the daemon in that moment.

## Acceptance criteria

- [ ] `run` prints the report and exits with the code of the job if its result is saved, as `wait` does, also when no daemon answers.
- [ ] A task that is saved as cancelled still gets the error (`docs/features/daemon.md`, "Errors").
- [ ] A test fails without the change, and an error after the end of a job whose result is not saved keeps its test.
- [ ] `docs/features/run.md`, "Errors", says so.

## Log

- 2026-12-30: filed by the implementer of `2026-12-29-a-run-that-gives-up-does-not-say-that-its-job-goes-on.md`.
