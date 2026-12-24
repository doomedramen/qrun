---
title: Keep the tests' commands from waiting for the children of other tests
status: in-progress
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

- [ ] A command of a test returns when it has ended, whatever other tests start at that moment; or it is
      written here why that is not worth its cost, and the tests that depend on such a time are named.
- [ ] A trial with a long-lived child in another thread shows it.

## Log

- 2026-12-24: filed from the work on `2026-12-24-two-unsteady-tests-of-the-idle-daemon.md`.
