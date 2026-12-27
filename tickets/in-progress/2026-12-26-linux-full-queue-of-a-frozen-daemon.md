---
title: Give up on a frozen daemon also when its connection queue is full on Linux
status: in-progress
milestone: 3. Released
priority: P3
area: daemon
created: 2026-12-26
raised-by: agent
owner: loop-implementer
branch: 2026-12-26-linux-full-queue-of-a-frozen-daemon
rejections: 0
---

## Problem

`docs/features/daemon.md` ("Errors") says that a command gives up on a daemon that does not answer after about 20 seconds. On Linux
that is not so once the queue of the socket is full: `UnixStream::connect` in `reach` (`src/pueue.rs`) then waits for a free place, without
a limit. Seen by hand in the Linux machine: daemon stopped with SIGSTOP, 1025 connections open, and `qrun status` had not ended after 45
seconds. It holds the lock while it waits if it queues a job. It takes many commands on a daemon that hangs, so it is rare. macOS
refuses the connection instead, and the command ends after 10 seconds.

## Acceptance criteria

- [ ] A command ends with one line and exit 2 also when the queue is full, within the time that "Errors" gives.
- [ ] A test fills the queue (connect without blocking until EAGAIN) and fails without the change.

## Notes

- The macOS half is `a_frozen_daemon_that_refuses_connections_is_not_called_lost` in `tests/integration.rs`.

## Log

- 2026-12-26: raised in the follow-ups of `2026-12-24-tests-for-the-daemon.md`.
- 2026-12-26 (orchestrator): moved to milestone 3, because it is too rare to hold up the review of milestone 2; the review pack names it.
