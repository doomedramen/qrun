---
title: Say that the job goes on when run or wait gives up on the daemon
status: in-progress
milestone: 3. Released
priority: P2
area: cli
created: 2026-12-29
raised-by: agent
owner: loop-implementer
branch: 2026-12-29-a-run-that-gives-up-does-not-say-that-its-job-goes-on
rejections: 0
---

## Problem

If the daemon does not answer for 20 seconds (frozen, or a machine that is overloaded), a `run` that has queued its job ends like this, exit 2:

```
qrun: queued task 1 in group heavy
qrun: the daemon is not available: no answer in 10s from process N: no answer within 5s, log ...
```

The job ran to its end, and `qrun wait 1` gave its result later. Tried with `kill -STOP` of a daemon in a `QRUN_HOME` of its own, and once more with a job that was still queued. An agent takes "not available" for a lost job and
queues it again, or runs it without qrun beside the one that goes on. When `run` is stopped by a signal, it does say `task 12 goes on: qrun wait 12 prints its result` (`docs/features/run.md`).

## Acceptance criteria

- [ ] When `run` or `wait` ends with an error after its task is known to be in the queue, the message also says that task ID may still run or have ended, and that `qrun wait ID` prints its result. It stays one line, and the exit code is the same.
- [ ] A `wait` for a number that the daemon has never shown says nothing of the kind.
- [ ] A test with a frozen daemon fails without the change.
- [ ] `docs/features/run.md` and `docs/features/submit-wait.md`, "Errors", have the line.

## Notes

- `run`, `wait` and `wait_for` in `src/cmd.rs`. `2026-12-29-a-full-disk-hides-the-result-of-a-job.md` changes the errors of `finalize`, which come out of `wait_for` too: do not work on both at once, and do not say it twice.

## Log

- 2026-12-29: filed from the bug hunt before the first release (`docs/research/2026-12-29-bug-hunt-before-the-first-release.md`).
