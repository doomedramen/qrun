---
title: Do not attach to a job that the daemon could not save
status: open
milestone: 2. Hardened
priority: P3
area: queue
created: 2026-12-25
raised-by: agent
owner: unassigned
branch:
rejections: 0
---

## Problem

Found by reading the code, not reproduced. When the queue file cannot be written, a `run` or `submit` takes its job
back. If the command is killed while it does that, the job is left in the daemon's memory only, held for up to 10
seconds (`docs/features/daemon.md`, "When the queue cannot be saved"). An identical command that comes in that
time attaches to it (`queue` in `src/cmd.rs`) and prints its id. If the queue still cannot be saved when the 10
seconds are over, the daemon ends, and the next one does not have the job. The id was a promise that the job
runs, and it does not.

## Acceptance criteria

- [ ] `run` and `submit` print the id of an identical queued job only if that job is in the queue file, or the
      daemon can save the queue at that moment. Otherwise one line, exit 125, that does not say more than is known.
- [ ] A test that fails on the commit before the change.
- [ ] `docs/features/daemon.md` still matches.

## Notes

- `queue` already asks this for its own job whose answer was lost: `in_queue_file`, then `Client::save`. An
  identical job has a mark of its own, at the end of its label.

## Log

- 2026-12-25: filed while working on 2026-12-25-refused-removal-is-taken-for-gone.md.
