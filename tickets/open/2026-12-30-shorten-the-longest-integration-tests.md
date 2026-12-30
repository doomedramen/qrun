---
title: Shorten the integration tests that take longest
status: open
milestone: 4. After the release
priority: P3
area: tests
created: 2026-12-30
raised-by: agent
owner: unassigned
branch:
rejections: 0
---

## Problem

The integration tests took 40 s on 2026-12-24, 75 s on 2026-12-27 and 122 s on 2026-12-29, a busy day (medians on the Mac). One run with the time of each test (2026-12-30, task 1692, load average 47 to 157;
[finding](../../docs/research/2026-12-30-tune-up.md)): 289 tests in 126 s, 997 s of test time in all with the unit tests.

- `a_log_is_never_held_in_memory` took 95 s and was among the last to end. It took more than 60 s in 29 suites of 2026-12-29. A debug build reads 40 MB eight times.
- 14 more tests took over 10 s, 189 s together. Those that were read wait for a limit of 10 s in qrun (`STASHED` in `src/cmd.rs`, `START_LIMIT` in `src/daemon.rs`), or do one thing after the other
  (`every_command_sets_the_limit_before_queued_jobs_go_on`, 24 s, six daemons).

## Acceptance criteria

- [ ] `a_log_is_never_held_in_memory` still fails with each of the two faults that `2026-12-29-memory-test-measures-the-test-program.md` names (the log read into memory by `wait`, and by `log --print`), and takes less than a third of its time, measured before and after on the same machine.
- [ ] For each of the 14 others the log says what it waits for, and it is shortened where that costs no coverage. A limit that users have is not changed for the tests.
- [ ] No test gets a shorter limit for its own patience: that would make it fail on a busy machine.
- [ ] The time of the whole integration suite before and after, one run each through the queue, with the load average.

## Notes

- Times for each test: `RUSTC_BOOTSTRAP=1 target/debug/deps/integration-HASH -Z unstable-options --report-time`, through the queue, after `cargo test --no-run`.
- Not known: whether more test threads would help. Many tests only wait, but a higher load makes others fail.

## Log

- 2026-12-30: filed by the tune-up.
