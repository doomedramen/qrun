---
title: Say that the job goes on when run or wait gives up on the daemon
status: done
milestone: 3. Released
priority: P2
area: cli
created: 2026-12-29
raised-by: agent
owner: loop-implementer
branch: 2026-12-29-a-run-that-gives-up-does-not-say-that-its-job-goes-on
rejections: 0
---

## Problem

If the daemon does not answer for 20 seconds (frozen, or a machine that is overloaded), a `run` that has queued its job ends like this, exit 2:

```
qrun: queued task 1 in group heavy
qrun: the daemon is not available: no answer in 10s from process N: no answer within 5s, log ...
```

The job ran to its end, and `qrun wait 1` gave its result later. Tried with `kill -STOP` of a daemon in a `QRUN_HOME` of its own, and once more with a job that was still queued. An agent takes "not available" for a lost job and
queues it again, or runs it without qrun beside the one that goes on. When `run` is stopped by a signal, it does say `task 12 goes on: qrun wait 12 prints its result` (`docs/features/run.md`).

## Acceptance criteria

- [x] When `run` or `wait` ends with an error after its task is known to be in the queue, the message also says that task ID may still run or have ended, and that `qrun wait ID` prints its result. It stays one line, and the exit code is the same.
- [x] A `wait` for a number that the daemon has never shown says nothing of the kind.
- [x] A test with a frozen daemon fails without the change.
- [x] `docs/features/run.md` and `docs/features/submit-wait.md`, "Errors", have the line.

## Notes

- `run`, `wait` and `wait_for` in `src/cmd.rs`. `2026-12-29-a-full-disk-hides-the-result-of-a-job.md` changes the errors of `finalize`, which come out of `wait_for` too: do not work on both at once, and do not say it twice.

## Log

- 2026-12-29: filed from the bug hunt before the first release (`docs/research/2026-12-29-bug-hunt-before-the-first-release.md`).
- 2026-12-30: done. `not_lost` in `src/cmd.rs` adds to an error `; task 12 may still run or have ended, so do not run its command again: qrun wait 12
  prints its result`, or `; task 12 has ended, so do not run ...` once the task was seen to be done. The exit code stays. Every way in which `run` and `wait` can
  end with an error after the ID is known:

  | Where | Error | What is added |
  |---|---|---|
  | `wait_for`, asking for the state | daemon frozen, lost, of another version or closed by a sandbox; lock cannot be taken; unreadable answer | may still run or have ended |
  | `wait_for`, a paused group cannot be resumed | as above | may still run or have ended; has ended if the last answer said so; nothing if the task was not in it |
  | `wait`, first look, the lock or `logs/` is closed to it (`check_lock`) | `a sandbox blocks qrun: ...`, `cannot lock ...` | as above |
  | `wait_for`, collecting after the end | the same, `cannot read the output of task 12`, or the daemon goes away when the task is removed (its result is saved then) | has ended |
  | `wait_for`, the task is not in the daemon and has no saved result | `task 12 is gone (...)`, `is gone and may have run: ...` | nothing: `wait` would print the same |
  | the log or the result cannot be saved | `task 12 has run and ended (exit 0), but its log is not saved: ...` | nothing: it is a note before the report, not the end, and says it all itself |
  | the report cannot be read or printed | `cannot read ...`, `cannot write to stdout: ...` | nothing: the exit code is that of the job |
  | `run`, before its task is certain (`queue`) | `not queued: ...`, `the job may have run, or may run later ...` | nothing: no ID is known for certain |
  | `run` or `wait` refused inside a job (`check_in_job`) | `... once this job has ended, qrun wait 13 prints its result` | nothing: it says it itself |
  | `cancel`, which collects with `wait_for` too | any of the errors above | nothing: the task may be cancelled and never have run, and `cancel` says itself that it `has ended, but cannot be collected` |
  | any of them with a full disk | `...: qrun wait ID still gives the result` | without `: qrun wait 12 prints its result`, which would be there twice |
  | any of them as process 1 of a container | | nothing, as for the line of a stopped `run` (decision of 2026-12-27, point 3). Not tried in a container |

  Three moments stay without the addition. A `wait` inside a job looks at its task once before `wait_for` (`check_wait`); if the daemon freezes between the two
  looks, there is only the error. And a `run` that finds the same command in the queue, and loses the daemon before it has attached, prints the
  error of the daemon alone (`queue`, not touched here). And a `wait` that first sees its task while a group is paused does not note that it has seen it; if the
  next look fails, there is only the error of the daemon.
- 2026-12-30: evidence, on macOS. `cargo test gives_up`: the 3 new tests pass, 3 runs of 3, 22 s each (the frozen daemon takes 20 s). With `not_lost` changed to return the
  error as it is, all 3 fail. `cargo test an_error_that_ends`: passes, 0.06 s. Raised: `2026-12-30-a-run-hides-a-result-that-is-saved.md`.
- 2026-12-30: rebased onto `2026-12-29-exit-code-2-or-125-without-a-daemon` (6ae6e67); the new tests expect exit 125 (`Error::QRUN`). On the rebased state, macOS:
  `cargo build` (11 s), `cargo clippy --all-targets -- -D warnings` (5 s) and `cargo fmt --check` pass; `cargo test gives_up` passes (22 s). The full suite, `scripts/q run -g qrun-mac -- gtimeout 600 cargo test`,
  exit 0, 293 integration and 181 unit tests, ran 1m53s, waited 0 s. Not run on Linux.
  A first run of the suite, before the rebase, has no result: task 1693 was killed (exit 137) after 2m15s, in the middle of the integration tests, when the session on this Mac ended.
  No test had failed by then.
- 2026-12-30: the review found that `cancel` printed the addition too, where it was false (a task cancelled before it ran) or there twice. `wait_for` now has a parameter
  `waits`, true for `run` and `wait` only. New test `a_cancel_that_loses_the_daemon_after_the_removal_does_not_say_that_the_job_goes_on`: fails with `true` in `cancel`, passes 3 of 3 without (2 s).
  Rebased onto `main` (642a12d). On macOS, all exit 0: `cargo build`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check` (1 s each, built before), `cargo test --lib` (181 tests, 7 s),
  `cargo test --test integration -- cancel wait gives_up` (60 tests, 26 s), `cargo test --test docs` (5 tests, 1 s). No full suite on this state: the merger runs both.
- 2026-12-30: closed by the merger. A `run` or `wait` that gives up on the daemon says that its job may still run or have ended, and how to get its result. Review: approved. Checks on the top of the stack it was landed in are in the merger's entry below, or in its report.
- 2026-12-30: merger, checks on the top of the stack of three branches (c0f046b). macOS: build (10 s), clippy (60 s) and fmt (under 1 s) pass; `scripts/q run -g qrun-mac -- gtimeout 600 cargo test --no-fail-fast` 501 passed, 0 failed, ran 2m24s after 0.2 s of waiting. Linux (`qrun-linux`): clippy (58 s), and `cargo test --no-fail-fast` 506 passed, 0 failed (143 s; job ran 3m23s with clippy, after 0.2 s of waiting).
