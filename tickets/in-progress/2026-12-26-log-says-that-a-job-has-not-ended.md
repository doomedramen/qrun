---
title: Let `log` say when the job has not ended
status: in-progress
milestone: 3. Released
priority: P2
area: logs
created: 2026-12-26
raised-by: human
owner: loop-implementer
branch: 2026-12-26-log-says-that-a-job-has-not-ended
rejections: 0
---

## Problem

`qrun log ID` of a running job prints the path of a copy that never grows. An agent that looks at the file twice takes the job for
hung. For a queued job `log --print` prints nothing at all. The human chose on 2026-12-26 that `log` says so
(`docs/decisions/2026-12-26-answers-to-the-review-pack-of-milestone-2.md`).

## Acceptance criteria

- [ ] For a running job, `log` prints one line on stderr, with and without `--print`:
      `qrun: task 44 is still running; this is a copy of its output so far`
- [ ] For a queued job: `qrun: task 45 is still queued`. For a paused or stashed one the line is true too.
- [ ] stdout does not change: the bare path, or with `--print` the exact bytes. The exit code does not change either.
- [ ] A job that has ended gets neither line, collected or not.
- [ ] A job that ends while `log` runs is not called running beside its full output, or the doc says why that can happen.
- [ ] `docs/features/log.md` describes it, and names a test for each statement that fails on the commit before the change.

## Notes

- `docs/research/2026-12-26-a-day-with-only-the-readme.md`, part 5.
- `docs/knowledge.md`, "Tell an agent, or a person, what they cannot see".
- That the README says it is a criterion of `2026-12-24-instructions-true-in-each-harness.md`, not of this ticket.

## Log

- 2026-12-26: filed from the human's yes to the ideas in the review pack of milestone 2.
