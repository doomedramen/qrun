---
title: On Linux, start no second daemon beside one whose directory was deleted
status: in-progress
milestone: 2. Hardened
priority: P2
area: daemon
created: 2026-12-24
raised-by: agent
owner: loop-implementer
branch: 2026-12-24-linux-second-daemon-beside-a-lost-one
rejections: 0
---

## Problem

`docs/features/daemon.md` ("Starting") promises one daemon for each `QRUN_HOME`, never two. When the
daemon's directory is deleted or moved while it runs, its lock and its socket are gone from the path. On macOS
launchd still knows the process, so the next command names it and exits 2
(`a_running_daemon_is_never_stopped` in `tests/integration.rs`). On Linux nothing notices: the next command
starts a second daemon, and its jobs overlap with those of the first one, which nobody can reach any more.

Tried on 2026-12-24 on Ubuntu 24.04 with a user manager: `qrun status`, `rm -rf "$QRUN_HOME/daemon"`,
`qrun status` (exit 0); then two `qrun daemon` run. Without a user manager nothing in the code prevents it
either (read, not run).

## Acceptance criteria

- [ ] On Linux, with a systemd user manager and without one, a command that finds the directory of a live
      daemon gone starts no second one: one line that names the process, exit 2, as on macOS. Or
      `docs/features/daemon.md` says, with a decision, where Linux differs and why.
- [ ] A test shows it in each case that is promised. `a_running_daemon_is_never_stopped` does not run on
      Linux today.
- [ ] Daemons of other `QRUN_HOME`s, and those in other containers, are not taken for the lost one.

## Notes

- `systemd_args` in `src/launch.rs` lets systemd pick the name of the unit. A name made from the hash that
  `label` gives would let systemd refuse the second one and tell the process id. Then a daemon that is
  just ending must not be in the way of the next one.
- Without systemd there is nobody to ask. The environment of a process (`/proc/PID/environ`) holds its
  `QRUN_HOME`, and `/proc/PID/exe` its program.
- `a_daemon_whose_directory_was_moved_does_not_end_under_its_job` starts a second daemon on purpose.

## Log

- 2026-12-24: found while working on `2026-12-24-suite-passes-on-linux.md`.
