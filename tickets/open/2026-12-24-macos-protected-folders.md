---
title: Check that queued jobs can use Documents, Desktop and Downloads on macOS
status: open
milestone: 2. Hardened
priority: P2
area: daemon
created: 2026-12-24
raised-by: agent
owner: unassigned
branch:
rejections: 0
blocked-by: 2026-12-24-daemon-reduced-priority.md
---

## Problem

macOS protects `~/Documents`, `~/Desktop`, `~/Downloads` and external volumes. It gives access
to the app that is responsible for a process. A command in a terminal uses the terminal's
permission. Since `2026-12-24-daemon-reduced-priority.md` launchd starts the daemon, so
`qrun` itself is probably the responsible program. A job in a project under `~/Documents`
could then fail with "Operation not permitted" or make macOS ask the user, although the same
command works in the shell. An unsigned or ad hoc signed binary may be asked about again
after every new build. Not run: trying it can open a dialog on the user's screen.

## Acceptance criteria

- [ ] The log says what happens to `qrun run -C ~/Documents/x -- ls` on a Mac where qrun has no
      permission yet, and again after `qrun` was rebuilt and its daemon restarted.
- [ ] If a job can fail for this reason, `docs/features/daemon.md` and the README say so and
      say what to allow.

## Log

- 2026-12-24: filed while building the launch through launchd.
