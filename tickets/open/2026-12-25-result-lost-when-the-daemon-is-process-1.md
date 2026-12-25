---
title: Keep the result of a job that leaves something running when the daemon is process 1
status: open
milestone: 2. Hardened
priority: P3
area: daemon
created: 2026-12-25
raised-by: agent
owner: unassigned
branch:
rejections: 0
---

## Problem

If `qrun daemon` is the first process of a container, the result of a job that leaves something running is lost:
`docker run ... qrun daemon`, then in it `qrun run -- sh -c 'sleep 200 & echo done; exit 3'` prints `result unknown (exit 125)`
in place of `failed (exit 3)`. A job that leaves nothing has its own result.

Process 1 becomes the parent of what the job has left. `ProcessGroupChild::try_wait` in the crate `process-wrap` then
reads the exit code of the first process, sees that there are more children in the group, and forgets the code. pueue
logs `Child 0 failed with io::Error`. What was left is ended all the same (`is_lost` in `src/results.rs`).

The daemon is process 1 only where somebody starts it so. qrun itself never does.

## Acceptance criteria

- [ ] The job above has its own result, or `docs/features/daemon.md` says that `qrun daemon` is not to be process 1.

## Log

- 2026-12-25: filed from `2026-12-24-end-what-a-finished-job-leaves.md`, seen with `ubuntu:24.04`.
