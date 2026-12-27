---
title: Let the test of a job ended while it is cancelled bear that the job is gone before CONT
status: open
milestone: 3. Released
priority: P2
area: tests
created: 2026-12-27
raised-by: agent
owner: unassigned
branch:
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

## Notes

- Found with `2026-12-26-status-watch-for-people.md`, whose change does not touch `cancel`.

## Log

- 2026-12-27 (implementer): filed.
