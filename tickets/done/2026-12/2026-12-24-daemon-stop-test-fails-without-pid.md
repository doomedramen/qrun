---
title: Find why the daemon-stop test found no process id after a successful status
status: done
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

- [x] The cause is found and written in the log, with the command that reproduces it.
- [x] It is fixed, in qrun or in the test, and a test covers it.

## Log

- 2026-12-24: filed by the merger.
- 2026-12-24: implementer. **Cause: the test, not qrun.** After SIGTERM pueue looks at its
  shutdown flag only every 300 ms (`daemon/task_handler.rs` in pueue 4.0.5) and answers until
  then. When the six `submit` of a round were done before that, the `status` of the next round was
  answered by the daemon that was still stopping. That daemon then removed its own `pueue.pid` and
  ended, before the test read the file. No other daemon was there, so none lost its file; a new
  daemon cannot lose it to the old one, which removes it while it still holds `daemon.lock`.
  - Reproduced on b93ac5d with the test printing the old process id, `pueue.pid` and the number of
    daemon starts in `daemon.log`: 60 repeats of `cargo test --test integration
    commands_do_not_fail_while_the_daemon_stops -- --exact --nocapture` in one
    `agentq run -g heavy -- sh loop.sh`: 3 failed with the panic of this ticket. All three were in
    round 2, 152 to 174 ms after the SIGTERM, with no `pueue.pid` and one daemon start in all. In 63
    of 294 rounds `pueue.pid` still named the daemon that had been told to stop.
- 2026-12-24: fixed in `tests/integration.rs`. Each round now goes on submitting, with new jobs,
  until the daemon it stopped has ended, so the next `status` cannot meet it. Every round now covers
  the moment in which the daemon goes away; before, some rounds ended too early for that. qrun and
  its documented behaviour are unchanged, so no doc changes.
  - The same loop with 150 repeats: 0 failed (21m30s).
  - The test still finds the fault it is for: with the repeat in `retry` (`src/cmd.rs`) switched
    off for a trial, 5 of 5 repeats failed with "the daemon is not available".
  - `cargo build`: ok. `agentq run -g heavy -- cargo test`: exit 0, 54 passed.
    `cargo clippy --all-targets -- -D warnings && cargo fmt --check`: no issues.
- 2026-12-24: merged. The daemon-stop test now waits for the stopped daemon to end. Review verdict: approve, no follow-ups. The reviewer confirmed the cause with trials of their own (status after SIGTERM answered while the old pueue.pid was still there, 8 of 8) but did not trigger the panic itself; that rests on the implementer's log (3 of 60 repeats). After rebase on `main`: `cargo build` ok; `agentq run -g heavy -- cargo test` exit 0, 58 passed; `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check` exit 0.
