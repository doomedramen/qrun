---
title: Find out why two processes of a cancelled job were still there, once on macOS
status: in-progress
milestone: 3. Released
priority: P1
area: daemon
created: 2026-12-29
raised-by: agent
owner: loop-implementer
branch: 2026-12-29-two-processes-of-a-cancelled-job-were-left-on-macos
rejections: 0
---

## Problem

In a full suite on macOS, on a machine with a load of about 100 to 140, `the_leader_of_a_session_or_group_can_have_ended_before_the_job_is_ended` failed once for `cancel`:

```
thread '<unnamed>' panicked at tests/integration.rs:4698:17:
assertion `left == right` failed: cancel
  left: ["82038", "82044"]
 right: []
```

After `cancel`, and after `wait` had said `killed`, two processes were still in a process group of the job whose leader had ended. In that group each process starts the next one and
ends, within a millisecond. If they really went on, a job works on beside the next one, which must never happen (`docs/goals.md`). If they were only about to end, it is the test
that asks too early. Nobody knows which.

It was seen in 1 of 2 full suites (tasks 1429 and 1430). The test alone then passed 12 times out of 12, at a load of up to 196.

## Acceptance criteria

- [ ] It is known whether such a process goes on after the job was reported as ended, for example by looking at its state and again a little later.
- [ ] If it does: no process of the group is left when the result is given. If it does not: the test waits, with a limit, and still fails if one goes on.

## Notes

- `src/tree.rs`, `Running::end_rest` and `end` in `src/jobs.rs`; `docs/features/daemon.md`, "The processes of a job".
- `897704b` ("Let the next job wait for what is still ending at the last moment") is the newest change near it, and was in the tested version.

## Log

- 2026-12-29: filed from the suite of `2026-12-29-other-users-can-get-into-the-queue.md`, whose change does not touch this code.
