---
title: Let the test of a job ended while it is cancelled bear that the job is gone before CONT
status: done
milestone: 3. Released
priority: P1
area: tests
created: 2026-12-27
raised-by: agent
owner: loop-implementer
branch: 2026-12-27-hangup-test-signals-a-job-that-is-gone
rejections: 0
---

## Problem

`a_job_that_the_system_ends_while_it_is_cancelled_is_cancelled` in `tests/integration.rs` failed once in a whole `cargo test` on the Mac
(task 915, 248 others passed):

```
thread '<unnamed>' panicked at tests/integration.rs:55:5:
kill -CONT 70476
```

`cancel_with_hangup` sends HUP and then CONT to the stopped job with `signal`, which fails the test if `kill` does. By its code the job can be gone
between the two: macOS can end a stopped process that gets HUP without the CONT (`2026-12-25-macos-ends-a-stopped-job-early.md`). That this is what
happened is inferred, not shown. The panic in the thread then leaves `ended` false, and the test fails.

## Acceptance criteria

- [x] The test does not fail if the job has ended by the HUP alone, and still fails if the job is not seen ended before the kill.
- [x] Other places that signal a job a second time after one that may end it are looked at.
- [x] `a_stopped_run_or_wait_says_that_its_job_goes_on` does not fail on a busy machine either (log below). First it is shown whether the test asks
      too early or `wait` really ends without its line. If it is `wait`, `wait` is cured and the test stays as strict as it is.
- [x] The other tests of `2026-12-26-stopped-wait-says-the-job-goes-on.md` are looked at for the same fault.

## Notes

- Found with `2026-12-26-status-watch-for-people.md`, whose change does not touch `cancel`.

## Log

- 2026-12-27 (implementer): filed.
- 2026-12-27 (orchestrator): now P1, because it holds up merges. While `2026-12-24-release-binaries.md` was merged, this test failed (task 974), and the one
  rerun failed in another: `a_stopped_run_or_wait_says_that_its_job_goes_on`, `tests/integration.rs:1101`, the stopped `wait` printed nothing in
  place of the line (task 978, load average about 50). Added as criteria here, because both are tests that a busy machine breaks.
- 2026-12-27 (implementer): done. Both causes were in the tests; one more way to lose the line was in qrun, and is cured too.
  - **The stopped `wait` (task 978): the test asked too early.** The helper took the second `Status` request for the sign that `wait` had
    seen its task. That holds outside a job only. The suite runs in a job of the queue, where `QRUN_HOLDERS` is set, and there `check_wait`
    asks twice before `wait_for` begins. So the signal could come before there was a line. Now the helper waits until `wait` has locked
    `waited/ID`, which it does right after it has its line (comment in `src/cmd.rs`). The expected output is the same as before.
  - **The job ended by HUP (tasks 915, 974): as the ticket supposed.** macOS ended the stopped job by the HUP alone, and the daemon had
    collected it before the CONT. A CONT that finds nothing is no failure any more. That the job is seen ended before the kill is still asserted.
  - **A fault of qrun, not the cause here:** the handler sets `alarm(1)` and then writes. A process that got no time for that second lost its
    line although stderr was free. Now, if stderr takes the line when the time is up, it has one more second, once (`src/stopped.rs`; `run.md`
    and the decision record say so). New test: `a_line_that_comes_late_is_written_if_stderr_takes_it`.
  - Provoked in scratch copies of the old and the new code, each through `scripts/q run -g heavy --`. A pause of 2 s before `wait` has its line,
    with `QRUN_HOLDERS` set (task 985): old fails with the very output of task 978, new passes; without the variable both pass. ALRM just before
    the write (task 985): old prints nothing, new prints the line. A CONT only when the job is gone (task 988): old fails with `kill -CONT`, new
    passes. (Task 985 ended with exit 1 because in `a_job_that_ends_with_its_own_code_while_it_is_cancelled_keeps_it`, old and new, the scratch
    copy held the CONT back, which that job needs to end: a fault of the trial, not of the test.)
  - Looked at, the tests of `2026-12-26-stopped-wait-says-the-job-goes-on.md`: `a_line_that_cannot_be_written_keeps_no_stopped_wait` used the
    same helper and showed less if it was early; cured with it. The others wait for the first note of `run`, which comes after the line, or for a
    lock that the test holds. `a_job_of_which_nothing_is_known_gets_no_mark` has no file to lock, so it counts requests still, now without
    `QRUN_HOLDERS`. The other tests that count requests are of `cancel`, `log` and `submit`: the first two do not read the variable, and those
    of `submit` count from `Stash` on.
  - Looked at, every `signal` in `tests/integration.rs`: no other test signals a job again after a signal that may end it. The pairs of STOP
    and CONT go to a daemon or a command of the test.
  - Checks on d100b14, after which only this log changed: `scripts/q run -g heavy -- gtimeout 600 cargo test` on macOS, task 989, exit 0 (257
    integration tests); clippy and `cargo test` in `qrun-linux`, task 990, exit 0 (259). `cargo build`, `cargo clippy --all-targets -- -D warnings`
    and `cargo fmt --check` on macOS, exit 0.
- 2026-12-27 (implementer): after the review, `a_line_that_comes_late_is_written_if_stderr_takes_it` takes the real ALRM back before it raises its own, so
  a child that stalls for a second cannot fail it. `cargo test --lib stopped`, clippy and `cargo fmt --check` on macOS: exit 0.
- 2026-12-27 (merger): merged. The tests of a stopped `wait` and of a job ended by HUP depend on a certain order of events, and a late line of a stopped
  call is still written. Review: approved, with the change it asked for made. Checks at ca62f93, on top of the two branches landed with it:
  `cargo build`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check` exit 0; `scripts/q run -g heavy -- gtimeout 600 cargo test`
  on macOS, task 1000, exit 0 (257 integration tests); clippy and `cargo test` in `qrun-linux`, task 1001, exit 0 (259).
