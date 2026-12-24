---
title: Find why the daemon-stop test found no process id after a successful status
status: in-progress
milestone: 1. Agreed behaviour
priority: P1
area: daemon
created: 2026-12-24
raised-by: agent
owner: loop-implementer
branch: 2026-12-24-daemon-stop-test-fails-without-pid
rejections: 0
---

## Problem

`commands_do_not_fail_while_the_daemon_stops` in `tests/integration.rs` failed once on `main`'s
code. Line 733, `e.daemon_pid().unwrap()`, got `None` directly after `qrun status` had exited 0:

    thread 'commands_do_not_fail_while_the_daemon_stops' panicked at tests/integration.rs:733:32:
    called `Option::unwrap()` on a `None` value
    test result: FAILED. 53 passed; 1 failed

The command was `agentq run -g heavy -- cargo test`, exit 101, on the branch
`research-2026-12-24-3` (712912e, docs and tickets only, so the code is that of e4d4d53, where
the same command had just passed with 54 tests). The round of the loop is not known. The cause
is not known; one thing to check is whether a daemon that is still stopping can remove the
process id file of the one that replaces it.

The merger merged and pushed 712912e in spite of this failure, by mistake: its command chain
did not stop on the exit code.

## Acceptance criteria

- [ ] The cause is found and written in the log, with the command that reproduces it.
- [ ] It is fixed, in qrun or in the test, and a test covers it.

## Log

- 2026-12-24: filed by the merger.
