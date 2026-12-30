---
title: Two tests give up too early on a busy Linux machine
status: open
milestone: 4. After the release
priority: P3
area: tests
created: 2026-12-29
raised-by: agent
owner: unassigned
branch:
rejections: 0
---

## Problem

Two tests of `tests/integration.rs` failed in one full run on Linux, while another release build and a second test suite ran on the same Mac. In the run before
and the one after they passed:

- `inside_a_job_only_a_wait_for_itself_is_refused`: `task 0 does not end`. `printed` gives a job 10 s. This job starts eight commands of qrun one after the other, two of them with a
  job in another queue, and needs about 4 s on a quiet machine.
- `linux::a_blocked_socket_is_no_daemon_that_does_not_run`: `it waited`. A `status` that is refused has to end within 5 s.

The first one was repeated 25 times on the busy machine with the change of `2026-12-27-lock-file-deleted-while-in-use.md` and 25 times with the `src/daemon.rs` from before it: 3 and 1
failures. With 60 s in place of 10 s, and the two in turns on a machine that got quiet, all 20 rounds of each passed (4.45 s and 4.49 s on average). So the job is slow, and does not hang. The second
one was not repeated.

A test that fails without a fault costs a full run each time, and hides a real one.

## Acceptance criteria

- [ ] Neither test fails because the machine is busy, and each still fails if the command hangs or waits for a daemon.
- [ ] The log says how that was shown, without a load test on the shared machine.

## Log

- 2026-12-29: filed by the implementer of `2026-12-27-lock-file-deleted-while-in-use.md`.
- 2026-12-30, tune-up: `inside_a_job_only_a_wait_for_itself_is_refused` also failed a full suite on the Mac, on 2026-12-27 (branch `2026-12-26-log-says-that-a-job-has-not-ended`). So it is not only Linux ([finding](../../docs/research/2026-12-30-tune-up.md)).
