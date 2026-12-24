---
title: Say what happens to the daemon on Linux when the user logs out
status: done
milestone: 2. Hardened
priority: P2
area: daemon
created: 2026-12-24
raised-by: agent
owner: unassigned
branch:
rejections: 0
---

## Problem

On Linux the daemon is a unit of the systemd user manager (`src/launch.rs`). By default systemd
ends that manager, and all its units, soon after the last session of the user closes. Somebody
who queues a job over SSH with `qrun submit` and disconnects would lose the running job;
queued ones wait for the next command. `loginctl enable-linger` prevents it. This follows from
how systemd works and was not run.

## Acceptance criteria

- [ ] Shown on Linux with systemd: what happens to a running job after the last logout, with and
      without lingering.
- [ ] `docs/features/daemon.md` ("Starting") says it for Linux as it does for macOS, and the README
      names `loginctl enable-linger` if it is needed.
- [ ] The README also says that logging out of macOS ends the daemon and its running jobs. Today it
      says only that the daemon "keeps running in the background".

## Log

- 2026-12-24: filed while building the launch through systemd.
- 2026-12-24: criterion on the README and macOS added by the research turn on docs against code.
- 2026-12-24: closed in the plan of milestone 2 without work of its own: all criteria are now in
  `2026-12-24-linux-daemon-outlives-its-caller.md`.
