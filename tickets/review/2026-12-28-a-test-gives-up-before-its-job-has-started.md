---
title: Find out why a_job_does_not_go_on_while_it_is_ended can say "not started"
status: review
milestone: 3. Released
priority: P2
area: tests
created: 2026-12-28
raised-by: agent
owner: loop-implementer
branch: 2026-12-28-a-test-gives-up-before-its-job-has-started
rejections: 0
---

## Problem

In a run of the whole suite on macOS, one of 257 tests in `tests/integration.rs` failed in its preparation:

```
$ scripts/q run -g heavy -- gtimeout 600 cargo test
thread '<unnamed>' panicked at tests/integration.rs:3813:17:
not started
test result: FAILED. 256 passed; 1 failed; ... finished in 79.51s
```

`a_job_does_not_go_on_while_it_is_ended` starts several daemons at once and gives each job 10 seconds until its `sleep` processes are seen. The cause is not known: a busy machine,
or a job that was really late or had another number of `sleep` processes than expected. The message does not tell these apart. The branch it ran on changed only docs and one line of another test.

## Acceptance criteria

- [ ] The cause is named with evidence. If it is a fault of qrun, it is fixed with a test that failed before.
- [ ] If the machine was only busy, the test no longer depends on its speed, and a failure in the preparation says how many processes it saw.

## Log

- 2026-12-28: filed by the implementer of `2026-12-26-readme-for-a-newcomer.md`.
- 2026-12-29 (orchestrator): the cause of the first failure stays unknown after 89 rounds without it. That is accepted if the review agrees with what is ruled out: the next failure says what it saw.
