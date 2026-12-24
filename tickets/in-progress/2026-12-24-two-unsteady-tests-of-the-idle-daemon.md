---
title: Make two tests of the idle daemon independent of the machine's load
status: in-progress
milestone: 2. Hardened
priority: P2
area: tests
created: 2026-12-24
raised-by: agent
owner: loop-implementer
branch: 2026-12-24-two-unsteady-tests-of-the-idle-daemon
rejections: 0
---

## Problem

Two tests in `tests/integration.rs` failed once each on macOS, in about 30 rounds of the tests of the
idle daemon. The daemon did nothing wrong in either, as far as is known.

- `an_idle_daemon_ends_itself_and_keeps_the_results`: `daemon_pid()` gave `None` right after a
  `submit`. Not reproduced in 24 further rounds with diagnostics. In those, the job was at most 15 ms
  old at that point and the idle limit is 1000 ms, so an early end is unlikely. They showed a likely
  cause: `ps -o stat=,command=` now and then prints a process of qrun as `R    (qrun)`, without its
  arguments, and `daemon_pid` accepts only a line that ends in `qrun daemon`. Every test that uses
  `daemon_pid` can meet this, and `Env`'s `drop` would then leave its daemon running.
- `a_daemon_that_ends_itself_keeps_the_commands_out`: `seen only 1 times`. It asks that the lock is
  seen taken in 2 of 6 rounds. Usually it is 3 to 6, but it depends on the timing.

## Acceptance criteria

- [ ] `daemon_pid` finds a live daemon also when `ps` prints its name without arguments, and still
      never takes somebody else's process for it.
- [ ] The second test does not fail because of how often it happened to see the lock taken, and still
      fails when the daemon gives the lock back before its end.
- [ ] `cargo test --test integration -- ends_itself` passes 20 times in a row, in jobs of less than 5
      minutes each.

## Log

- 2026-12-24: filed from the work on `2026-12-24-daemon-upgrade.md`.
