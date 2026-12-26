---
title: Give each job its share of the time when several must be ended, also after one that cannot be
status: in-progress
milestone: 2. Hardened
priority: P2
area: daemon
created: 2026-12-26
raised-by: agent
owner: loop-implementer
branch: 2026-12-26-each-job-gets-its-share-of-the-time
rejections: 0
blocked-by: 2026-12-25-group-with-a-process-of-another-user.md
---

## Problem

Since `2026-12-25-group-with-a-process-of-another-user` the jobs that must be ended together share one limit of 3 seconds
(`src/jobs.rs`). Three things do not fit `docs/features/daemon.md` ("each gets its share") and point 4 of
`docs/decisions/2026-12-26-a-process-of-another-user-can-be-the-jobs-on-macos.md`. The first two were seen with unit probes.

1. After a crash, `Left::settle` returns at the first job that cannot be ended. The jobs after it get no share, and live on in
   every further try. No new job starts meanwhile (exit 2), so nothing overlaps. By reading: a job that needs longer than its
   share to die now gives exit 2 although time is left.
2. On macOS `end` returns `Ok` for a process that is still ending when its share is over, and `end_all_left` does not try it
   again. It counted as gone after 1.5 s with 2 jobs and after 0.6 s with 5, where the doc says 3 s. The next job could then
   meet its port or its lock. Unlikely: such endings were measured at up to 36 ms.
3. If the queue cannot be saved, the 3 seconds count again for each job. Only the decision record says so.

## Acceptance criteria

- [ ] `Left::settle` goes through all jobs before it reports the one that stands in the way, and uses the time that is left for
      those that were late.
- [ ] A process that is still ending when its share is over is tried again in the time that is left, when jobs finish and after
      a crash.
- [ ] The daemon is held up no longer than `docs/features/daemon.md` says; the doc names the exception of 3.
- [ ] A test for each of 1 and 2 that failed before, and does not depend on load.
- [ ] As before: no signal to a process that is not confirmed as the job's.

## Log

- 2026-12-26 (orchestrator): filed from the review of `2026-12-25-group-with-a-process-of-another-user`.
