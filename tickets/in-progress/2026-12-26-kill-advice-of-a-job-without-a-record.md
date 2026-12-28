---
title: Do not name a process of another container in the advice of a job without a record
status: in-progress
milestone: 3. Released
priority: P3
area: daemon
created: 2026-12-26
raised-by: agent
owner: loop-implementer
branch: 2026-12-26-kill-advice-of-a-job-without-a-record
rejections: 0
---

## Problem

A job that cannot record itself says `... stop the daemon (kill N) ...` (`shell_command` in `src/jobs.rs`). N is the number of the
daemon as the daemon knows it. A command in another container that shares `QRUN_HOME` shows that line too, and there N is somebody else's
process or none. The line for a daemon that cannot be reached had the same fault, and now names a process only if
`lost::is_daemon_for` knows it. `another daemon is running (process N)` in `lifetime_lock` (`src/daemon.rs`) has such a number too, without
a `kill`. Found by reading the code, not tried.

## Acceptance criteria

- [ ] No line tells anyone to `kill N`, or names process N as the daemon, unless N is that daemon for whoever reads the line.
- [ ] A test in a PID namespace of its own shows it, as `a_number_from_another_container_is_not_named` does.

## Log

- 2026-12-26: raised in the follow-ups of `2026-12-24-tests-for-the-daemon.md`.
- 2026-12-26 (orchestrator): moved to milestone 3, because it is too rare to hold up the review of milestone 2; the review pack names it.
