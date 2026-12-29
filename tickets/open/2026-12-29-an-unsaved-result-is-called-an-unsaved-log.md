---
title: Say that the result is not saved when only the JSON cannot be written
status: open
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

If only the `.json` cannot be written (Linux, after the move), the line says `its log is not saved: cannot write ....json`, though the log is in `logs/`. Seen in 2 of 2 `wait`s on a full tmpfs.

## Acceptance criteria

- [ ] The line says that the result is not saved, and where the log is.
- [ ] A test shows it, and the docs of the command agree.

## Log

- 2026-12-29: filed from the review of `2026-12-29-a-full-disk-hides-the-result-of-a-job.md`.
