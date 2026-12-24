---
title: Say that a sandbox blocks qrun instead of that the daemon is not running
status: review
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

- [ ] When the socket cannot be used because of a permission error (`EPERM` or `EACCES`,
      from creating the socket or from connecting), qrun does not try to start a daemon. It
      prints one line that says a sandbox blocks it and that `qrun` has to be allowed to
      run outside the sandbox, exit 2.
- [ ] A permission error on the lock file or the log directory gives the same line in place
      of "cannot lock .../lock", when the socket is reachable but qrun's files are not
      writable.
- [ ] A dead daemon (`ECONNREFUSED`, or no socket file) outside a sandbox still starts one.
- [ ] On macOS a test runs qrun under `sandbox-exec` with a daemon running and checks
      the line and the exit code. The choice by error code is unit-tested.
- [ ] `docs/features/daemon.md` ("How it is launched", "Errors") says the above.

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
