---
title: Do not show an early snapshot as the whole log of a job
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

After `qrun log ID` on a running job, deleting the daemon's output file makes `wait ID` show that early snapshot as the whole log. The exit code is right. Seen 2 of 2 on macOS, with the older qrun too. The line for a full disk recommends this deletion.

## Acceptance criteria

- [ ] The report says that the log is incomplete, or the snapshot is not used.
- [ ] A test shows it, and the docs of the command agree.

## Log

- 2026-12-29: filed from the review of `2026-12-29-a-full-disk-hides-the-result-of-a-job.md`.
