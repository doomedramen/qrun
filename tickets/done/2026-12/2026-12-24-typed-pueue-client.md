---
title: Talk to the daemon directly and drop the pueue program
status: done
milestone: 1. Agreed behaviour
priority: P1
area: queue
created: 2026-12-24
raised-by: human
owner: loop-implementer
branch: 2026-12-24-typed-pueue-client
rejections: 0
blocked-by: 2026-12-24-built-in-daemon.md
---

## Problem

With the daemon built in, `src/pueue.rs` still runs the `pueue` program and parses its
JSON. So pueue must still be installed, and two known faults remain
(`docs/research/2026-12-24-spec-research.md`, "Edge cases", 1 and 12): output that is
not UTF-8 is lost while the job is reported ok, and any failure of the program is
reported as a daemon that is not running.

## Acceptance criteria

- [x] `src/pueue.rs` uses the blocking client and the message types of `pueue-lib`,
      pinned with `=` to the version the `pueue` crate uses. Nothing runs the `pueue`
      program, `QRUN_PUEUE` is gone, and the test suite passes with no `pueue` on
      `PATH`.
- [x] A job's output is copied from the daemon's log file byte for byte: a job that
      prints bytes that are not UTF-8 has exactly those bytes in its saved log. `log ID`
      on a running job gives what it has printed so far.
- [x] `run` and `wait` return within 1 second of the end of the job. While they wait, the
      pause between two questions to the daemon is a constant of at least 250 ms.
- [x] The daemon is stopped with SIGTERM while one `run` is blocked on a running job and
      another on a queued one. The first reports its job as killed, exit 137. The second
      goes on waiting and reports its job as usual.
- [x] An error answer from the daemon is printed as one line with its reason, exit 125.
      Exit 2 is only for a daemon that cannot be started or reached.
- [x] A variable in the caller's environment that is not UTF-8 is left out of the job's
      environment and does not make the command fail.
- [x] Each behaviour above has a test, and no existing test is weakened.
- [x] `README.md` (Install) no longer asks for pueue. The "not yet built" notes in
      `docs/architecture.md` and `docs/features/daemon.md` name only what is still
      missing.
- [x] A daemon that is alive but frozen (SIGSTOP) does not block `qrun status` for ever:
      the client has a timeout.

## Notes

- `docs/architecture.md` ("Parts", "How a job flows"), `docs/features/daemon.md`
  ("When the daemon goes away"), and the proof,
  `docs/research/2026-12-24-built-in-daemon-proof.md`.
- Keep the public shape of `Client`, `Task`, `State` and `Outcome` where it fits, so
  that `src/cmd.rs` changes little.

## Log

- 2026-12-24: filed.
- 2026-12-24: from the review of `2026-12-24-built-in-daemon.md`: with the daemon stopped
  by SIGSTOP, `qrun status` blocked with no limit (cut off at 25s).
- 2026-12-24: the merged `2026-12-24-built-in-daemon.md` already makes a blocked `run`
  survive a daemon restart (`docs/decisions/2026-12-24-daemon-lifetime-lock.md`). This
  ticket must keep that.
- 2026-12-24: done. `src/pueue.rs` talks to the daemon through `BlockingClient` and the types
  of `pueue-lib` `=0.32.0` (what `pueue` 4.0.5 uses); `QRUN_PUEUE` is gone. It makes the
  connection itself, because `BlockingClient::new` allows no time limit. `wait_for` asks once
  every 250 ms (`POLL` in `src/cmd.rs`, checked at compile time). Choices for the human to
  review: `docs/decisions/2026-12-24-client-time-limit-and-lock.md` (5 s per answer, tasks
  collected under the lock, a label on each queued task). `spawn` in `src/daemon.rs` is
  untouched. `cancel` on a queued task no longer ignores a failed removal.
  - `env PATH=$HOME/.cargo/bin:/usr/bin:/bin:/usr/sbin:/sbin cargo test` (no `pueue` there),
    through `agentq run -g heavy --`: exit 0, 20 unit and 35 integration tests passed.
  - `cargo build`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check`: pass.
  - Tests, in the order of the criteria: `the_pueue_program_is_not_used`;
    `output_is_saved_byte_for_byte`; `run_and_wait_return_within_a_second_of_the_end`;
    `a_blocked_run_survives_a_stopped_daemon` (was there, unchanged);
    `an_error_answer_from_the_daemon_is_one_line`; `a_variable_that_is_not_utf8_is_left_out`;
    `a_frozen_daemon_does_not_block_for_ever` (about 20 s). Also
    `several_waiters_all_get_the_result`, `log_of_a_queued_job_is_empty`.
  - The new tests on the old `src/`: the program, bytes, variable, frozen and queued-log tests
    fail. The error-answer, one-second and waiters tests pass there too (the waiters' race
    showed only now and then).
  - The unit tests that parsed pueue's JSON are replaced by ones on the typed state, with the
    same checks and more; `parses_log_output` went with the function it tested.
  - By hand, 40 rounds of SIGTERM to the daemon with 6 `run`, a `submit` and a `cancel` at the
    same time: all 240 `run` exit 0, each job ran exactly once, no `cancel` failed. A `run` of
    10 s used 0.04 s of CPU.
  - Not covered, from reading only: on Linux, connecting to a frozen daemon would block once
    the socket's queue of waiting connections is full. Linux was not tested.
- 2026-12-24: review verdict: approve with changes. Merged. `src/pueue.rs` talks to the
  daemon through `pueue-lib`; the `pueue` program is no longer used. After the rebase on
  `main`: `cargo build`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check`
  pass; `agentq run -g heavy -- cargo test` exit 0, 20 unit and 35 integration tests.
  Follow-up added to `2026-12-24-saved-result-line.md`.
