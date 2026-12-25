---
title: Never delete the log of a daemon that is alive
status: done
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

- [x] A command never deletes or empties `daemon.log` while a daemon is alive, whether that daemon
      answers or not.
- [x] A log over 1 MB is still started afresh when a new daemon is started, and the reason why a new
      daemon failed is still found in it (`last_error`).
- [x] One command that waits its full time for a daemon that is alive but gives no answer adds less than
      10 KB to the log. The steps for a daemon that answers nobody without being frozen: move
      `daemon/shared_secret` away.
- [x] A queue file that could not be read and was kept is still named when the command that started that daemon
      ended before it could say so: by the next command, or `docs/features/daemon.md` says where to look.
- [x] With the socket open and the files of qrun closed (Codex with network on), `qrun wait ID` ends at once with the
      sandbox line, exit 2, as `README.md` and `docs/features/daemon.md` ("Errors") say: it looks at the lock before it
      waits. Now it blocks until the job ends (6.5 s for `sleep 6`).
- [x] On Linux, root with a `QRUN_HOME` that is a sticky world-writable folder with somebody else's `lock` in it is
      not told that a sandbox blocks qrun (likely `fs.protected_regular` = 2, which access(2) does not reflect).
- [x] The Linux sandbox test also checks connect(2) without a daemon. It skips that because "only socket(2) shows the
      sandbox at once", but in the trial of the reviewer connect(2) showed it too.
- [x] The tests that kill a daemon after a `submit` wait first until the queue has noted what they rely on, with a
      limit and without collecting the result. `launchd::a_blocked_socket_is_no_daemon_that_does_not_run` got 137 instead
      of 0 when the sandboxed commands in between were quick.
- [x] Each behaviour has a test that fails on the commit before the change.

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
- 2026-12-25 (implementer): what changed.
  - `daemon.log` over 1 MB is emptied by the new daemon once it holds the lifetime lock, by no command
    ([decision](../../docs/decisions/2026-12-24-the-daemon-empties-its-own-log.md)).
  - One connection for each try (there were three), and the pause between tries at a daemon that listens but does not
    answer grows from 20 ms to 1 s. By hand on macOS, without `shared_secret`: exit 2 after 10.4 s, 5.4 KB more in the log.
  - `wait` opens the lock file and looks at the log folder before it waits, if the task is still in the daemon.
  - The lock file is opened without `O_CREAT` if it is there, so root can use one of somebody else in a sticky folder.
  - The kept queue file: only documented (`docs/features/daemon.md`, "After an upgrade").
- 2026-12-25 (implementer): new tests against the old code (`main` at e9b11c5) and the new, through the queue, with
  `cargo test --test integration -- NAMES` (tasks 327, 335, 341).
  - Fail before, pass after: `a_command_leaves_the_log_of_a_living_daemon_alone` and `a_frozen_daemon_does_not_block_for_ever`
    (macOS and Linux), `files_closed_by_a_sandbox_are_said_before_a_job_is_queued` (macOS, 3 of 3 rounds: "it waited"),
    `a_lock_of_somebody_else_in_a_sticky_folder_is_no_sandbox` (Linux as root, `fs.protected_regular` 2; before:
    "a sandbox blocks qrun: cannot lock").
  - Pass before too, because the behaviour is not new: `a_new_daemon_starts_a_large_log_afresh`, and connect(2) without a
    daemon in the Linux `a_blocked_socket_is_no_daemon_that_does_not_run`, where only the test was missing.
- 2026-12-25 (implementer): criterion added on request of the orchestrator, the race in
  `launchd::a_blocked_socket_is_no_daemon_that_does_not_run` (`left: Some(137), right: Some(0)`, tasks 326, 327 and 334). It
  waits for "Done" in the queue file now, at most 10 s; 3 of 3 rounds pass. Its Linux twin queues no job. Of the other
  tests that kill a daemon after a `submit` only `a_job_that_had_started_does_not_run_again_after_a_crash` had the gap: it
  reads "Running" from the queue file and did not wait for it. Also: `qrun_under` hands on no `QRUN_HOLDERS`, because inside
  a job of the queue `wait` takes the lock anyway, which hid the old behaviour.
- 2026-12-25 (implementer): speed, old and new debug build: 50 `status` with a daemon that is well 0.36 s and 0.34 s, 5 stops and
  starts 6.8 s and 6.9 s.
- 2026-12-25 (implementer): `cargo test` through the queue after the rebase onto 9177e85: macOS 81 + 154 + 4 passed, 0 failed
  (task 347); Linux with a systemd user manager 78 + 146 + 4 passed, 0 failed (task 348). `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check` and
  `cargo build` pass.
- 2026-12-25 (merger): closed. No command deletes or empties the log of a living daemon; a new daemon starts a large one afresh. On the rebased branch `cargo build`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check` and `cargo run -- status` exit 0, and `scripts/q run -g heavy -- cargo test` exit 0 (task 359). Review: approved.
