---
title: Say that a sandbox blocks qrun instead of that the daemon is not running
status: open
milestone: 2. Hardened
priority: P2
area: daemon
created: 2026-12-24
raised-by: agent
owner: unassigned
branch:
rejections: 0
blocked-by: 2026-12-24-daemon-reduced-priority.md, 2026-12-24-typed-pueue-client.md
---

## Problem

Inside the sandbox of an AI agent, connecting to the daemon's socket fails with `EPERM`,
also when the daemon runs. qrun takes that for a daemon that is not running. Today it says
to start pueue. With `docs/features/daemon.md` ("How it is launched") built as written, it
would try launchd, be refused, and say to run `qrun status` once in a terminal. Neither
helps: the person does it and gets the same line again. `docs/features/daemon.md`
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
      of "cannot write .../lock", when the socket is reachable but qrun's files are not
      writable.
- [ ] No socket file and launchd refuses: the line does not promise that running
      `qrun status` in a terminal is enough by itself.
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
