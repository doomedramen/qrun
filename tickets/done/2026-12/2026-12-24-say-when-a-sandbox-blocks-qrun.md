---
title: Say that a sandbox blocks qrun instead of that the daemon is not running
status: done
milestone: 2. Hardened
priority: P2
area: queue
created: 2026-12-24
raised-by: agent
owner: loop-implementer
branch: 2026-12-24-say-when-a-sandbox-blocks-qrun
rejections: 0
---

## Problem

Inside the sandbox of an AI agent, connecting to the daemon's socket fails with `EPERM`,
also when the daemon runs. qrun takes that for a daemon that is not running. It waits 10
seconds for an answer or, with no daemon running, tries launchd and is refused, and only then says
something. Where qrun's own folder is not writable it stops even earlier, with "cannot lock .../lock". `docs/features/daemon.md`
("Errors") asks for one line with the reason.

Steps to see it (the commit before this ticket, macOS, a daemon running): run
`sandbox-exec -f P.sb qrun status`, where `P.sb` is `(version 1)(allow default)(deny
network-outbound (remote unix-socket))`. Results under profiles like those of Claude Code
and Codex are in the finding.

## Acceptance criteria

- [x] When the socket cannot be used because of a permission error (`EPERM` or `EACCES`,
      from creating the socket or from connecting), qrun does not try to start a daemon. It
      prints one line that says a sandbox blocks it and that `qrun` has to be allowed to
      run outside the sandbox, exit 2.
- [x] A permission error on the lock file or the log directory gives the same line in place
      of "cannot lock .../lock", when the socket is reachable but qrun's files are not
      writable.
- [x] A dead daemon (`ECONNREFUSED`, or no socket file) outside a sandbox still starts one.
- [x] On macOS a test runs qrun under `sandbox-exec` with a daemon running and checks
      the line and the exit code. The choice by error code is unit-tested.
- [x] `docs/features/daemon.md` ("How it is launched", "Errors") says the above.

## Notes

- `docs/research/2026-12-24-agent-sandboxes.md`: the errors for each case.
- On Linux the error can come from `socket()` itself (Claude Code) or from `connect()`
  (Codex). Read in their source, not run.

## Log

- 2026-12-24: filed from the research turn on agent sandboxes.
- 2026-12-24: from the review of `2026-12-24-daemon-reduced-priority.md`: `launchd()` in
  `src/launch.rs` deletes `launchd.plist` and boots out the loaded definition before it knows
  that launchd will accept a new one. With the daemon stopped, a second path of the binary run
  under `sandbox-exec` (network allowed, no `job-creation`) exited 2, and the original path could
  then no longer start the daemon from that sandbox. No job is lost; one unsandboxed command
  should repair it.
- 2026-12-24: plan of milestone 2: wording of the problem brought up to date with the code; the criterion on
  launchd's definition moved to `2026-12-24-daemon-upgrade.md`.
- 2026-12-24 (orchestrator): area `queue` instead of `daemon`: it changes how a command finds and reaches the queue.
- 2026-12-24 (implementer): new `src/sandbox.rs` decides who is to blame for a permission error, and `forbidden` in
  `src/pueue.rs` ends a command at a forbidden socket or secret before it starts a daemon. `lock` in `src/daemon.rs`
  and `queue` also check the folders for logs and for `last-id` before anything is queued.
  - Not as the first criterion reads: `EACCES` that the owner or mode of the file explains gives that reason and no word
    of a sandbox. No daemon is started then either. Read-only files on Linux get "if this command runs in a sandbox".
    See `docs/decisions/2026-12-24-how-qrun-tells-a-sandbox.md`.
  - The line about launchd's refusal has the same advice, and outside a sandbox no longer names one. A `launchd.plist`
    that could not be replaced was reported as "File exists"; it now gives the real reason.
  - Checks, on the code rebased onto `9e5d76c`: `scripts/q run -g heavy -- cargo test --no-fail-fast` on macOS exit 0
    (80 unit, 152 integration, 4 of `scripts/q`; task 302), and `cargo test --no-fail-fast` in the machine `qrun-linux`
    exit 0 (77, 143, 4; task 306). `cargo build`, clippy with `-D warnings` on both systems and `cargo fmt --check` are clean.
  - Tests: `a_blocked_socket_is_no_daemon_that_does_not_run` (macOS with `sandbox-exec`, Linux with seccomp),
    `files_closed_by_a_sandbox_are_said_before_a_job_is_queued`, `a_file_that_is_closed_to_everybody_is_no_sandbox`,
    `a_socket_in_a_closed_folder_is_no_sandbox`, and the unit tests in `src/sandbox.rs`. A dead daemon that is started
    again: the first of these after `kill -KILL`, and `the_queue_goes_on_after_the_daemon_was_stopped`.
  - By hand on Linux, with `QRUN_HOME`: bubblewrap 0.9.0 (read-only files, the "if" line; with seccomp the certain one),
    Landlock (the certain one), `fakeroot`, a folder of root and `chattr +i` (no word of a sandbox). With another `HOME`
    and no `QRUN_HOME`, both kinds of sandbox name the folder in the user database.
  - An earlier full run on Linux failed in `a_cancel_that_cannot_be_saved_leaves_the_task_queued`: `lock` then created
    `logs/`. It no longer does. Another failed in `tests/q.rs` with "Text file busy", a race between its tests:
    2 of 200 parallel runs, 0 of 200 on one thread. Filed as `2026-12-24-text-file-busy-in-the-tests-of-q.md`.
  - Three of the new macOS tests were also run directly, not through the queue, to see them inside `sandbox-exec`: they
    say that they test nothing there, and pass.
- 2026-12-24 (merger): review approved, three follow-ups folded into `2026-12-24-log-of-a-live-daemon-deleted.md`.
  Merged: a permission error from a sandbox is now said in one line with the advice to run `qrun` outside it, exit 2,
  and no daemon is started. On the rebased branch: `cargo build`, `cargo clippy --all-targets -- -D warnings`,
  `cargo fmt --check` and `cargo run -- status` exit 0; `scripts/q run -g heavy -- cargo test` exit 0 (task 318).
