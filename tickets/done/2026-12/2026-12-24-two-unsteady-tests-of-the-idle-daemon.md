---
title: Make two tests of the idle daemon independent of the machine's load
status: done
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

- [x] `daemon_pid` finds a live daemon also when `ps` prints its name without arguments, and still
      never takes somebody else's process for it.
- [x] The second test does not fail because of how often it happened to see the lock taken, and still
      fails when the daemon gives the lock back before its end.
- [x] `cargo test --test integration -- ends_itself` passes 20 times in a row, in jobs of less than 5
      minutes each.

## Log

- 2026-12-24: filed from the work on `2026-12-24-daemon-upgrade.md`.
- 2026-12-24: implementer. **No fault of the daemon was found, and the cause guessed above for the first
  test was not confirmed.** Neither failure came back, so what follows is the likely cause, not a proven one.
  - `(qrun)` without arguments was seen only for a daemon that was ending. A trial daemon asked with
    `ps -o stat=,command=` 1000 times while 40 jobs were queued, and 60 fresh daemons asked 15 times
    each right after a `submit`: always `qrun daemon`. After SIGTERM: 58 times `(qrun)`.
  - 24 rounds of the tests of the idle daemon in parallel, with `daemon_pid` printing why it gives
    `None`: 24 passed, and `ps` never printed a live daemon without its arguments.
  - Likely cause: `Command::output` returned late, and the daemon had rightly ended itself after its
    1000 ms. On macOS a pipe is made first and marked close-on-exec after that, so a child that
    another thread starts in between keeps it open until it ends. A trial program with one thread that
    starts `sleep 1.5` and two that call `output()` of `true`: 1 of 10019 calls took 1.51 s. One test here has a daemon as its child for
    about 5 s. This can also make a round of the second test see nothing.
  - By reading `end_when_idle`: a job queued since the daemon's last look changes `last_id`, and that
    look is taken under the lock that `submit` holds, so the daemon cannot end early under it.
- 2026-12-24: changed in `tests/integration.rs` only. qrun behaves as before, so no doc changes.
  - `daemon_pid` goes by `daemon.lock`: it has to be held and to name the same process as `pueue.pid`.
    `ps` only has to know the process as qrun, with or without arguments.
    `a_leftover_pid_file_does_not_stop_the_daemon` also checks that a foreign id in both files is not
    taken.
  - The first test lets its job end only after it has read the process id. A daemon that ends under a
    running job still fails it.
  - The second test goes on until it has seen the lock taken 4 times, at most 100 rounds. Trials with a
    changed `src/daemon.rs`, reverted since: with the lock given back right after the SIGTERM, 8 of 8
    runs failed with "the lock came too early"; with the lock never taken, it failed with "seen only 0
    times" (after 160 s, the 100 rounds).
  - `cargo test --test integration -- ends_itself`, 10 times in each of two jobs through `scripts/q run
    -g heavy`: 20 of 20 passed, 1m37s and 1m33s.
  - `scripts/q run -g heavy -- cargo test`: exit 0. `cargo build`, `cargo clippy --all-targets -- -D
    warnings`, `cargo fmt --check`: exit 0. macOS only; nothing in the change is special to it.
  - Raised: `2026-12-24-test-commands-wait-for-foreign-children.md`.
- 2026-12-24: review: approve with changes; the changes are follow-ups, added to
  `2026-12-24-tests-for-the-daemon.md`. Merged by the merger; after the rebase onto `main`, `cargo build`,
  `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check`, `cargo run -- status` and
  `scripts/q run -g heavy -- cargo test` (116 and 4 passed): all exit 0.
