---
title: Give up on a frozen daemon also when its connection queue is full on Linux
status: done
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

- [x] A command ends with one line and exit 2 also when the queue is full, within the time that "Errors" gives.
- [x] A test fills the queue (connect without blocking until EAGAIN) and fails without the change.

## Notes

- The macOS half is `a_frozen_daemon_that_refuses_connections_is_not_called_lost` in `tests/integration.rs`.

## Log

- 2026-12-26: raised in the follow-ups of `2026-12-24-tests-for-the-daemon.md`.
- 2026-12-26 (orchestrator): moved to milestone 3, because it is too rare to hold up the review of milestone 2; the review pack names it.
- 2026-12-27 (implementer): `connect` in `src/pueue.rs` replaces `UnixStream::connect` in `reach` and in `forbidden`, which would have
  waited just as long. It sets the send timeout of the socket (5 seconds, `ANSWER_LIMIT`) before it connects; on Linux that is also the
  limit for `connect`. The socket stays a blocking one, and close-on-exec. When the limit is over, the daemon counts as one that listens
  and does not answer, so none is started beside it. Once connected, a command has the full 5 seconds for the answer, as before.
  With a limit Linux ends `connect` with EINTR after a signal (Ctrl-Z and `fg`), so it is tried again then.
  - A daemon that is only busy, but gives no place in its full queue for 5 seconds, now counts as silent for that try. Without a limit
    a frozen one cannot be told from it. The tries go on as for any daemon that does not answer.
  - `socket2` is a direct dependency now, because the standard library cannot set anything before it connects. tokio had brought the same
    version already, so `Cargo.lock` gains no package.
  - Linux machine, `cargo test --test integration a_frozen_daemon_with_a_full_queue`: with the old `src/pueue.rs` it fails (`still running
    after 120s: status`), with the new one it passes in 21 seconds. It fills the queue until `WouldBlock`, once `/proc` says that all
    threads of the daemon have stopped.
  - By hand there, own `QRUN_HOME`, daemon stopped, 1025 connections: before, `status` and `submit` still ran after 60 seconds. Now
    `status` ends after 20.8 and `submit` after 15.3, exit 2, `no answer in 10s from process N: no answer within 5s`. A `status` that was
    itself stopped and continued while it waited, and whose daemon went on after 4 seconds, ended with exit 0, with the same daemon.
  - macOS: `scripts/q run -g heavy -- cargo test`: exit 0 (task 861). Linux: `scripts/q run -g heavy -- orb -m qrun-linux bash -lc
    'cd ~/lfq && cargo test'`: exit 0. `cargo clippy --all-targets -- -D warnings` on both and `cargo fmt --check`: clean.
- 2026-12-27, merger: closed. On Linux a command now gives up on a frozen daemon whose connection queue is full. The review verdict was approve, with the changes asked for made. Checked on all four branches stacked on `main`: `cargo build`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check` and `cargo test --no-run` exit 0 at each step; on the top, `scripts/q run -g heavy -- cargo test` exit 0 (task 883, integration 231 passed) and on Linux (OrbStack) clippy and `cargo test` exit 0 (task 884, integration 233 passed).
