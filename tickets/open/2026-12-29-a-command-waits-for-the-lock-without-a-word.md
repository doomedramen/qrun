---
title: A command that waits long for the lock says who holds it, and launchctl has a limit
status: open
milestone: 4. After the release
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
- 2026-12-29: three more ways into this, from the bug hunt (`docs/research/2026-12-29-bug-hunt-before-the-first-release.md`). They belong to this ticket; it stays P3, because each takes something that hangs.
  - Linux, a `systemd --user` that hangs (stopped with SIGSTOP): `qrun run -- echo hi` took 91 s without a word, with the lock held, then went on with a detached daemon. 1 of 1. A limit for `systemctl` cures it. Not simply for `systemd-run`: to give up on that could
    leave a start under way.
  - `QRUN_CONFIG` as a named pipe without a writer: `submit` hangs for ever with the lock held, and so do all other callers, 3 of 3. `queue` in `src/cmd.rs` reads the file under the lock. The file has to be a plain one, and be read before the lock or with a limit; the comment
    there says why it is read after it.
  - Seen once, not explained: a daemon that ended itself when idle was gone only after about 2 minutes, and all commands waited meanwhile. launchd reported `exit(1)`, which `end_when_idle` calls 5 s after its SIGTERM. Not seen again in about 230 idle ends. So the holder can be the daemon
    too, and the line has to be able to name it.
- 2026-12-29: that **another user** can hold the lock is `2026-12-29-other-users-can-get-into-the-queue.md`.
