---
title: Put right two lines about a full disk, on an unsaved result and on which file in task_logs to delete
status: open
milestone: 4. After the release
priority: P3
area: cli
created: 2026-12-29
raised-by: agent
owner: unassigned
branch:
rejections: 0
---

## Problem

1. If only the `.json` cannot be written (Linux, after the move), the line says `its log is not saved: cannot write ....json`, though the log is in `logs/`. Seen in 2 of 2 `wait`s on a full tmpfs.
2. The line with exit 125 for a daemon that finds the disk full names the folder `task_logs`, but the files there carry the number of pueue, not the ID of qrun (task 3 was `1.log`). A user can delete the wrong one. (`Error::daemon` in `src/pueue.rs`)

## Acceptance criteria

- [ ] 1: the line says that the result is not saved, and where the log is.
- [ ] 2: the line or the docs say how to find the right file, for example the largest.
- [ ] A test shows each, and the docs of the command agree.

## Log

- 2026-12-29: filed from the review of `2026-12-29-a-full-disk-hides-the-result-of-a-job.md`.
- 2026-12-30: `2026-12-29-the-full-disk-line-names-files-by-another-number.md` merged into this one, as point 2, by a research turn.
