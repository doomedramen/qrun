---
title: A command that waits long for the lock says who holds it, and launchctl has a limit
status: open
milestone: 3. Released
priority: P3
area: daemon
created: 2026-12-29
raised-by: agent
owner: unassigned
branch:
rejections: 0
---

## Problem

`lock()` in `src/daemon.rs` waits for `~/.cache/qrun/lock` without a limit and says nothing. `run`, `submit` and `cancel` take it, and so does a `wait` inside a job. While another process held the lock, `run`
printed nothing until a time limit from outside ended it, after 12 s (the review of `2026-12-28-a-test-gives-up-before-its-job-has-started.md`; the same when tried again). The job is not queued then.

The lock is normally held for a moment. It takes a qrun that is suspended while it holds it, or one that hangs. One way to hang: `output()` in `src/launch.rs` waits for `launchctl` (on Linux for
`systemd-run` and `systemctl`) without a limit, and a command that starts the daemon holds the lock meanwhile. By reading; a `launchctl` that hangs has not been seen.

To see the silence, with a `QRUN_HOME` of your own: hold an exclusive `flock` on `$QRUN_HOME/lock`, then `qrun run -- true`.

## Acceptance criteria

- [ ] A command that has waited some seconds for the lock says so once on stderr, and who holds it, or that this cannot be told. The lock file does not name its holder today.
- [ ] `launchctl`, `systemd-run` and `systemctl` have a limit, and the message after it names the command that did not answer.
- [ ] A test for each of the two fails without the change.
- [ ] The docs say what a user sees, and what to do about a suspended holder.

## Log

- 2026-12-29: found by the review of `2026-12-28-a-test-gives-up-before-its-job-has-started.md`; checked in the code and tried.
