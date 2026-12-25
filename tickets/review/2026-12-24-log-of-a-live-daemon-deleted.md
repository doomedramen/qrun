---
title: Never delete the log of a daemon that is alive
status: review
milestone: 2. Hardened
priority: P2
area: queue
created: 2026-12-24
raised-by: agent
owner: loop-implementer
branch: 2026-12-24-log-of-a-live-daemon-deleted
rejections: 0
blocked-by: 2026-12-24-unreadable-queue-file.md
---

## Problem

`docs/architecture.md` ("Where data lives") says that `daemon.log` is started afresh when it is over
1 MB at a start. But `start` in `src/daemon.rs` deletes it before it looks whether a daemon is alive,
and it is called whenever the daemon gives no answer. So a command that meets a frozen daemon deletes
the log that could say why, and its error then names a file that does not exist. The daemon writes on
into the deleted file, so the log stays missing until the next daemon.

While `start` waits it also connects every 20 ms and hangs up, and pueue logs a warning each time: 225
KB in 10 seconds from one command. A few commands take the log over the 1 MB by themselves.

Steps to see it, with a `QRUN_HOME` of your own: `qrun status`; `head -c 1100000 /dev/zero | tr '\0' x
>> $QRUN_HOME/daemon/daemon.log`; `kill -STOP` the daemon (its id is in `daemon/pueue.pid`); `qrun
status` (20 s, exit 2); the log is gone. `kill -CONT` it afterwards.

## Acceptance criteria

- [ ] A command never deletes or empties `daemon.log` while a daemon is alive, whether that daemon
      answers or not.
- [ ] A log over 1 MB is still started afresh when a new daemon is started, and the reason why a new
      daemon failed is still found in it (`last_error`).
- [ ] One command that waits its full time for a daemon that is alive but gives no answer adds less than
      10 KB to the log. The steps for a daemon that answers nobody without being frozen: move
      `daemon/shared_secret` away.
- [ ] A queue file that could not be read and was kept is still named when the command that started that daemon
      ended before it could say so: by the next command, or `docs/features/daemon.md` says where to look.
- [ ] With the socket open and the files of qrun closed (Codex with network on), `qrun wait ID` ends at once with the
      sandbox line, exit 2, as `README.md` and `docs/features/daemon.md` ("Errors") say: it looks at the lock before it
      waits. Now it blocks until the job ends (6.5 s for `sleep 6`).
- [ ] On Linux, root with a `QRUN_HOME` that is a sticky world-writable folder with somebody else's `lock` in it is
      not told that a sandbox blocks qrun (likely `fs.protected_regular` = 2, which access(2) does not reflect).
- [ ] The Linux sandbox test also checks connect(2) without a daemon. It skips that because "only socket(2) shows the
      sandbox at once", but in the trial of the reviewer connect(2) showed it too.
- [ ] The tests that kill a daemon after a `submit` wait first until the queue has noted what they rely on, with a
      limit and without collecting the result. `launchd::a_blocked_socket_is_no_daemon_that_does_not_run` got 137 instead
      of 0 when the sandboxed commands in between were quick.
- [ ] Each behaviour has a test that fails on the commit before the change.

## Notes

- `docs/research/2026-12-24-pueue-boundary.md`, part 1.
- The connections come from `Client::unreachable` in `src/pueue.rs`, which `start` and `exchange` call.
- `2026-12-24-daemon-upgrade.md` and `2026-12-24-say-when-a-sandbox-blocks-qrun.md` change the same
  part of the code.

## Log

- 2026-12-24: filed from the research turn on the pueue boundary.
- 2026-12-24 (orchestrator): area `queue` instead of `daemon`: it changes how a command finds and reaches the queue.
- 2026-12-24 (orchestrator): one more criterion from the review of `2026-12-24-unreadable-queue-file.md` (read in the code there, not tried).
- 2026-12-24 (merger): three more criteria from the review of `2026-12-24-say-when-a-sandbox-blocks-qrun.md`, which changes the same code.
