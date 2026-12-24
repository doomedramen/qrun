---
title: Compare a job with a shell that has no extra files open
status: in-progress
milestone: 2. Hardened
priority: P1
area: tests
created: 2026-12-24
raised-by: agent
owner: loop-implementer
branch: 2026-12-24-mac-test-red-on-github
rejections: 0
---

## Problem

The first CI run on `main` (`gh run view 51626061519 --log-failed`, commit fc0005c) is red on macOS
because of one test, `a_job_does_not_notice_that_it_is_recorded` in `tests/integration.rs`. It compares
the output of a job with that of a shell that the test starts itself. All is equal but the count of
`ls /dev/fd | wc -l`: 5 in the job and 9 in the test's own shell. On Linux it is 4 and 6, in both jobs.

So the job is as it should be, and the reference is not: `cargo test` on GitHub's machine has files
open that a child inherits, and the test's own shell gets them. The daemon does not have them. The same
would happen to anybody who runs the tests from a program that leaves files open.

## Acceptance criteria

- [ ] The test passes also when the test program itself was started with extra files open that a child
      inherits, for example `cargo test ... 7</dev/null 8</dev/null`. Before the change that command
      fails; the log shows both.
- [ ] The test still fails if the way qrun starts a job leaves a file open in it, or adds something to
      its environment or its command line. The log shows it for an extra open file.
- [ ] Nothing in `src/` changes.
- [ ] After the merge the macOS job of the CI on `main` is green. The implementer cannot see that; the
      log names it as the one open point.

## Notes

- `2026-12-24-suite-passes-on-linux.md` lists the other five tests that fail on Linux.

## Log

- 2026-12-24: filed by the orchestrator from the first CI run.
