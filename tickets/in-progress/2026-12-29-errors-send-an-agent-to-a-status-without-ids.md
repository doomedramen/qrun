---
title: Name status --json in the errors that say where a job may still show up
status: in-progress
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

- [ ] The three errors lead an agent to the ids whatever another caller did before, for example `(then qrun status --json shows it)`, or the log
      says why they stay.
- [ ] `docs/features/cancel.md`, which quotes two of them, says the same.
- [ ] When `status` prints its one line does not change.

## Notes

- At a terminal, a person always gets the table from plain `status`, which is easier to read than `--json`.

## Log

- 2026-12-29: filed by the implementer of the ticket about the block.
