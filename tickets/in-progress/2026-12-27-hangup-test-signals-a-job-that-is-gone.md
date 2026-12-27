---
title: Let the test of a job ended while it is cancelled bear that the job is gone before CONT
status: in-progress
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

- [ ] The test does not fail if the job has ended by the HUP alone, and still fails if the job is not seen ended before the kill.
- [ ] Other places that signal a job a second time after one that may end it are looked at.
- [ ] `a_stopped_run_or_wait_says_that_its_job_goes_on` does not fail on a busy machine either (log below). First it is shown whether the test asks
      too early or `wait` really ends without its line. If it is `wait`, `wait` is cured and the test stays as strict as it is.
- [ ] The other tests of `2026-12-26-stopped-wait-says-the-job-goes-on.md` are looked at for the same fault.

## Notes

- Found with `2026-12-26-status-watch-for-people.md`, whose change does not touch `cancel`.

## Log

- 2026-12-27 (implementer): filed.
- 2026-12-27 (orchestrator): now P1, because it holds up merges. While `2026-12-24-release-binaries.md` was merged, this test failed (task 974), and the one
  rerun failed in another: `a_stopped_run_or_wait_says_that_its_job_goes_on`, `tests/integration.rs:1101`, the stopped `wait` printed nothing in
  place of the line (task 978, load average about 50). Added as criteria here, because both are tests that a busy machine breaks.
