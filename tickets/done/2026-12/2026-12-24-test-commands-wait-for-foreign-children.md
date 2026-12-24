---
title: Keep the tests' commands from waiting for the children of other tests
status: done
milestone: 2. Hardened
priority: P3
area: tests
created: 2026-12-24
raised-by: agent
owner: loop-implementer
branch: 2026-12-24-test-commands-wait-for-foreign-children
rejections: 0
---

## Problem

The tests in `tests/integration.rs` run as threads of one process and start their commands with
`Command::output` and piped `Command::spawn`. On macOS Rust makes a pipe first and marks it
close-on-exec after that. A child that another thread starts in between inherits the pipe and keeps it
open, so `output()` returns only when that child has ended too, although its own command is long done.

Seen in a trial program: one thread starts `sleep 1.5` every 15 ms, two threads call `output()` of
`true`. 1 of 10019 calls took 1.51 s. Some tests have children that live for seconds, such as a daemon
started by hand. A test that needs its next step within a time (an idle limit, for example) can then
fail about once in many runs, with nothing wrong in qrun. No failure has been traced to it for certain.

## Acceptance criteria

- [x] A command of a test returns when it has ended, whatever other tests start at that moment; or it is
      written here why that is not worth its cost, and the tests that depend on such a time are named.
- [x] A trial with a long-lived child in another thread shows it.

## Log

- 2026-12-24: filed from the work on `2026-12-24-two-unsteady-tests-of-the-idle-daemon.md`.
- 2026-12-24: `own_files_only` in `tests/integration.rs` marks every file above stderr close-on-exec in
  the child, between fork and exec. `Env::command` and `Background::start` use it, and so does the one
  `sleep 60` that a test starts directly, so all children that live for seconds are covered. Not
  covered: helpers such as `ps`, `kill`, `launchctl` and a few direct starts of qrun. Each ends by
  itself soon, and can hold up another test's command no longer than it lives. The unit tests in `src/`
  and `tests/q.rs` are processes of their own, and are unchanged.
- 2026-12-24: trial, a program of its own: one thread starts `sleep 1.5` every 15 ms, four threads call
  `output()` of `true`, 60 s each way. Without the marking 15 of 118937 calls took over 0.7 s (longest
  1.51 s); with it 0 of 171122 (longest 9 ms).
- 2026-12-24: new test `a_command_of_a_test_keeps_no_pipe_of_another_test_open` makes such a pipe itself,
  so it does not depend on luck. `cargo test --test integration keeps_no_pipe`: passes; with the line in
  `Env::command` taken out it fails with "the pipe was open until the command ended".
- 2026-12-24: checks after the rebase onto `main`: `scripts/q run -g heavy -- cargo test` ok (59, 120 and 4
  passed), `cargo build`, `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check` ok. Time
  of `tests/integration.rs` before the rebase: 41.6 s with 117 tests, against 41.5 s with 116 in an
  earlier run without this change. After it: 44.8 s with 120 tests.
- 2026-12-24: review: approve with changes; the change is a follow-up, added to
  `2026-12-24-tests-for-the-daemon.md`. Merged by the merger; after the rebase onto `main`, `cargo build`,
  `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check`, `cargo run -- status` and
  `scripts/q run -g heavy -- cargo test` (121 and 4 passed): all exit 0.
