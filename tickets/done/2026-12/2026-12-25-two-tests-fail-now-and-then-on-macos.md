---
title: Find out why two tests fail now and then on macOS, one of which looks like an overlap
status: done
milestone: 2. Hardened
priority: P1
area: queue
created: 2026-12-25
raised-by: agent
owner: loop-implementer
branch: 2026-12-25-two-tests-fail-now-and-then-on-macos
rejections: 0
blocked-by:
---

## Problem

Two tests in `tests/integration.rs` each failed once in a full `cargo test` on macOS. Repeated alone, eight at a time, they
also fail with the code of `main`.

**`the_next_job_starts_once_nothing_is_left_of_the_one_before_it`**: the second job prints `alone` once and not twice. So
it still saw a process of one of the two process groups that the first job had left. By the docs nothing of it is alive then, so
this would be an overlap, which is on the "Must never happen" list. Or the test is wrong: `check_alone` leaves out only
`Z` in the `stat` of `ps`, and a process that is just ending may be listed with another state. Not looked into.
1 of 168 rounds failed on `main` (a494378), 1 of 176 on the branch
`2026-12-25-submit-as-the-first-process-of-a-container`.

**`a_job_can_leave_something_running_on_purpose`**: `echo next` gets `killed (exit 137)` in place of exit 0. This is a fault
of the test, by its daemon log and by reading. `e.job_group("a");` drops the `JobGroup` at once, and its `Drop` kills the group. So
the running job is dead before the daemon is. If the daemon notices that in time, it starts `echo next`, and is killed while that
one runs. Then `killed` is the right answer. It comes in clusters, as the load changes: 14 of 288 rounds on e60431f, 0 of 312
and 12 of 184 on a494378; on the branch above 25 of 288, 49 of 248, and 5 of 184 in turns with the 12 of 184.

How to see it: start the test binary eight times at once with `--exact NAME`, through the queue, for 200 seconds.

## Acceptance criteria

- [x] It is known which process the second job saw in the first test, and in which state. If it was alive, the overlap is
      ended; if not, the test does not count it.
- [x] The second test keeps the `JobGroup` until the daemon has ended. Other tests that call `job_group` and drop what it
      returns are looked at.
- [x] Both tests pass in 200 seconds of such rounds.

## Log

- 2026-12-25: found while the suite ran for `2026-12-25-submit-as-the-first-process-of-a-container`.
- 2026-12-26: what the second job saw in the first test. `check_alone` now prints it. Eight at once for 270 s through the
  queue, code of `main` with only that change: 18 of 312 rounds failed, and all 18 saw the same: one
  `sleep 60` of the group `-own`, state `S`, parent 1. So it was alive.
- 2026-12-26: whose fault that was. The test's. It dropped what `job_group` returns, and so killed the group `-own` while the
  job ran. Control: the old test, and the one that keeps the group, side by side, four at once each, 280 s, both with the qrun
  of `main`, and `Drop` printing what it kills: old 4 of 185 failed, new 0 of 169. In all 4, `Drop` had found
  only the subshell, just before that started `sleep 60`. The `sleep` lost its parent that way and had a group of its own. By
  [the docs](../../docs/features/daemon.md#what-a-job-leaves-running) such a process has detached itself and is not ended. The
  test now keeps the group. So it also checks now that qrun ends it, which it did not before.
- 2026-12-26: another fault, in qrun, found on the way with a small C program: on macOS `proc_pidinfo` calls a process gone up to
  36 ms before it lets go of its port (197 of 200 rounds). The next job could start in that time. `src/jobs.rs` now waits for it
  ([decision](../../docs/decisions/2026-12-26-a-process-that-is-ending-is-waited-for.md)). Without the fix
  `a_process_that_is_ending_is_waited_for` fails (`round 1`).
- 2026-12-26: `a_job_can_leave_something_running_on_purpose` keeps the group until the daemon has ended. `JobGroup` is
  `#[must_use]` now, so clippy rejects a test that drops it at once. There is no other one: `assert_gone` uses it within one line, after the
  job is over.
- 2026-12-26: rounds of both tests, eight at once for 200 s through the queue, with the fix: 152 of 152 and 152 of 152. After that
  only the quoting in `check_alone` was changed: the first `cargo test` on macOS had failed in
  `a_job_is_ended_before_the_next_one_starts_after_a_crash`, because `run_beside` takes no single quote.
- 2026-12-26: Linux, `cargo test` in `qrun-linux` through the queue, with that change: 107, 2, 213 and 4 passed, 0 failed.
- 2026-12-26: macOS, `scripts/q run -g heavy -- cargo test`: 108, 2, 216 and 4 passed, 0 failed (task 654). `cargo build`, `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check` pass.
- 2026-12-26: closed by the merger. `tests/integration.rs` keeps the `JobGroup`, and on macOS `src/jobs.rs` waits until a process
  that is ending holds nothing any more. Reviewer: approve with changes (e030d9c); the follow-ups are in
  `2026-12-25-group-with-a-process-of-another-user`. After the rebase on 78f19fa, `cargo build`,
  `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check` and `cargo test --no-run` exit 0, and
  `scripts/q run -g heavy -- cargo test` exits 0 (task 669).
