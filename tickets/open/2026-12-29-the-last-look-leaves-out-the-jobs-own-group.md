---
title: List the job's own process group again before the last look
status: open
milestone: 4. After the release
priority: P3
area: daemon
created: 2026-12-29
raised-by: agent
owner: unassigned
branch:
rejections: 0
---

## Problem

On macOS `stop` in `src/tree.rs` does not list the job's own group again before its last look (`l.group != job`). `end` in `src/jobs.rs` empties that group, but a process that is born there unseen and moves to a group of its own before that would be missed, and would go on beside the next job. Found by reading, never seen.

## Acceptance criteria

- [ ] The last look covers the job's own group too, or the ticket log says why such a process cannot get through.
- [ ] A test shows it, if the code changes. `cancel` of a job with 200 processes is not slower.

## Log

- 2026-12-29: filed from the review of `2026-12-29-two-processes-of-a-cancelled-job-were-left-on-macos.md`.
