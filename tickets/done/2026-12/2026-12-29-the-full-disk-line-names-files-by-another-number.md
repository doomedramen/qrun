---
title: Say which file in task_logs to delete when the disk is full
status: done
milestone: 3. Released
priority: P3
area: cli
created: 2026-12-29
raised-by: agent
owner: unassigned
branch:
rejections: 0
---

## Problem

The line with exit 125 on a full disk names the folder `task_logs`, but the files there carry pueue's number, not the ID of qrun (task 3 was `1.log`). A user can delete the wrong one.

## Acceptance criteria

- [ ] The line or the docs say how to find the right file, for example the largest.
- [ ] A test shows it, and the docs of the command agree.

## Log

- 2026-12-29: filed from the review of `2026-12-29-a-full-disk-hides-the-result-of-a-job.md`.
- 2026-12-30: merged into `2026-12-29-an-unsaved-result-is-called-an-unsaved-log.md` by a research turn: both are about what qrun says when the disk is full, and come from the same review. Nothing was changed in the program.
