---
title: Do not let two jobs wait for each other's group
status: in-progress
milestone: 2. Hardened
priority: P2
area: queue
created: 2026-12-24
raised-by: agent
owner: loop-implementer
branch: 2026-12-24-two-jobs-wait-for-each-other
rejections: 0
---

## Problem

`docs/features/run.md` ("Inside a job") refuses a `run` that waits for the job it is in, or for one
which that job was queued from. Two jobs that were queued separately can still wait for each other: one
in `heavy` calls `run -g gpu`, one in `gpu` calls `run -g heavy`. With a limit of 1 both groups stand
still until somebody cancels one of the two, and nothing says why.

Steps to see it, with a private `QRUN_HOME`:

```
qrun submit -g heavy -- sh -c 'sleep 1; qrun run -g gpu -- echo a'
qrun submit -g gpu -- sh -c 'sleep 1; qrun run -g heavy -- echo b'
```

After 8 seconds `qrun status` showed both jobs running and both inner tasks queued. `qrun cancel` of
the two jobs freed the queue.

From reading the code, not tried: the same happens when a job attaches, through dedupe, to a task that
was queued from elsewhere and that itself calls `run` in the group of the attaching job. `QRUN_HOLDERS`
of that task does not name the job that attached.

## Acceptance criteria

- [ ] `docs/features/run.md` says what happens in both cases, by the decision procedure in
      `docs/decisions/README.md`.
- [ ] The commands above behave as it says, and so does the case with the attached task.
- [ ] Each behaviour has a test that fails on the commit before the change.

## Notes

- A job knows its holders from `QRUN_HOLDERS` (`src/holders.rs`; `docs/architecture.md`, "Inside a
  job"). Which job waits for which task is not recorded anywhere today.
- Options: refuse the second of the two waits; or only advise in the README against a `run` in another
  group from inside a job.

## Log

- 2026-12-24: filed while working on `2026-12-24-job-that-calls-qrun-hangs.md`.
