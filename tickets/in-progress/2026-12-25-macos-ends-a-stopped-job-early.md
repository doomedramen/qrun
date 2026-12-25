---
title: On macOS a stopped job can end before the rest of it has
status: in-progress
milestone: 2. Hardened
priority: P1
area: queue
created: 2026-12-25
raised-by: agent
owner: loop-implementer
branch: 2026-12-25-macos-ends-a-stopped-job-early
rejections: 0
blocked-by:
---

## Problem

`cancel`, a daemon that stops, and the daemon after a crash stop a job (SIGSTOP), end what it has started, and end its
first process last (`src/tree.rs`). `docs/features/cancel.md` promises that nothing of the job is alive when the next
job of the group starts. The first process staying until then is what keeps the place in the group taken.

On macOS it does not always stay. When a process of the job's own group ends whose parent has ended before it, so that
launchd is its parent, the system takes the group for orphaned. It sends SIGHUP and SIGCONT to a group in which something
is stopped. The daemon runs in the session of launchd, which is why such a parent counts.

- The first process dies of the SIGHUP. If the daemon looks at its jobs just then (every 300 ms), it starts the next
  job, although other processes of this one may still be about to be ended, in most cases for a few milliseconds. That
  would be an overlap, which is on the "Must never happen" list. By reading, not seen.
- A first process that catches SIGHUP goes on until the kill. If it ends with a code of its own, `cancel` says
  `had already ended, failed (exit 3)`. Tried: it is so (the review of `2026-12-24-tests-for-the-commands`).

Seen, and repaired with `2026-12-24-tests-for-the-commands`: `cancel` said `had already ended, killed (exit 137)` of a
job that it had ended itself.

How to see it: stop every process of a job `sh -c '(sleep 60; true); true'` and kill the inner shell, then the `sleep`:
the first process is gone, 2 of 2 times. With the `sleep` first it stays, 2 of 2 times.
`a_job_that_the_system_ends_while_it_is_cancelled_is_cancelled` meets it every time.

## Acceptance criteria

- [ ] On macOS the daemon does not start the next job of the group while anything of the cancelled one is alive, also
      for a job with a process that launchd has inherited. A test shows it with a part of the job in a process group of
      its own that is still there when the first process ends.
- [ ] What `cancel` says of a job that catches SIGHUP and ends with a code of its own is decided and tested.
- [ ] The same is looked at for a daemon that stops, and for the one after a crash.
- [ ] A test covers the `!own_code` guard in `cancel()`: a copy of `a_job_that_the_system_ends_while_it_is_cancelled_is_cancelled`
  whose job starts with `trap 'exit 3' HUP`. Without the guard all tests on `cancel` pass, yet `cancel` says `cancelled task 0`
  of a job that `wait` reports as `failed (exit 3)`.

## Notes

- Within the job's own group all processes are killed at once, in no order. Ending each one before its parent helps where
  the parent is alive, and not where launchd has inherited the process before.
- What is outside the job's own group could be ended before anything in it.

## Log

- 2026-12-25: found by a test of `2026-12-24-tests-for-the-commands` that failed once in about 110 rounds.
- 2026-12-25: from the review of `2026-12-24-tests-for-the-commands`: a criterion on the `!own_code` guard added; the job that catches SIGHUP is tried, not only read.
