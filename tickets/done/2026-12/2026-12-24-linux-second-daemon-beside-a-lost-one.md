---
title: On Linux, start no second daemon beside one whose directory was deleted
status: done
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

- [x] On Linux, with a systemd user manager and without one, a command that finds the directory of a live
      daemon gone starts no second one: one line that names the process, exit 2, as on macOS. Or
      `docs/features/daemon.md` says, with a decision, where Linux differs and why.
- [x] A test shows it in each case that is promised. `a_running_daemon_is_never_stopped` does not run on
      Linux today.
- [x] Daemons of other `QRUN_HOME`s, and those in other containers, are not taken for the lost one.

## Notes

- `systemd_args` in `src/launch.rs` lets systemd pick the name of the unit. A name made from the hash that
  `label` gives would let systemd refuse the second one and tell the process id. Then a daemon that is
  just ending must not be in the way of the next one.
- Without systemd there is nobody to ask. The environment of a process (`/proc/PID/environ`) holds its
  `QRUN_HOME`, and `/proc/PID/exe` its program.
- `a_daemon_whose_directory_was_moved_does_not_end_under_its_job` starts a second daemon on purpose.

## Log

- 2026-12-24: found while working on `2026-12-24-suite-passes-on-linux.md`.
- 2026-12-25 (implementer): before it starts a daemon on Linux, a command looks in `/proc` for a `qrun daemon` of the same
  user that was started for this directory and sees the same folder there (`src/lost.rs`). One is waited for, and named after
  10 seconds, exit 2, as on macOS. Why this way, and where it does not find one: `docs/decisions/2026-12-25-a-lost-daemon-is-found-in-proc.md`.
  - `a_daemon_whose_directory_was_moved_does_not_end_under_its_job` now starts its second daemon by hand on every system.
  - Tried by hand on Ubuntu 24.04 with systemd 255, `qrun status; rm -rf "$QRUN_HOME/daemon"; qrun status`: exit 2 after 10 s,
    `no answer in 10s from process N`, with a user manager and without, also with a daemon that the qrun of `d961e41`
    had started. The `qrun` of `d961e41` as the second command: exit 0 and two daemons.
  - Tried in throwaway containers that share process ids (`docker run --pid=container:NAME`): the lost daemon of a container with its own folder at
    the same path is in nobody's way (exit 0), nor is one of another user. In two containers with one shared folder it is
    found (exit 2). Under `unshare -Ur` it is not found, as documented.
  - Checks on `e9043cb`, on `main` at `d961e41`: `scripts/q run -g heavy -- cargo test` on macOS: 167 integration tests passed, 0 failed.
    The same suite in the machine `qrun-linux`, with a user manager and with both variables unset: 165 and 165 passed, 0 failed, and
    the machine allows the mount namespace that `a_lost_daemon_of_another_container_is_in_nobodys_way` needs.
    `cargo build`, `cargo clippy --all-targets -- -D warnings` (macOS and Linux) and `cargo fmt --check`: clean.
- 2026-12-25 (merger): merged, closed. Review verdict: approved with changes; the follow-ups are in
  `tickets/open/2026-12-25-submit-as-the-first-process-of-a-container.md`. What changed: on Linux a command looks in `/proc`
  for a live daemon of its directory before it starts one. Checks on macOS, rebased on `749cf39`: `cargo build`,
  `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check`, `cargo run -- status` and
  `scripts/q run -g heavy -- cargo test` (task 478, 167 integration tests passed, 0 failed) all exit 0.
