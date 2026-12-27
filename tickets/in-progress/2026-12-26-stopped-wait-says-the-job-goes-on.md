---
title: Let a stopped `run` or `wait` say that its job goes on
status: in-progress
milestone: 3. Released
priority: P2
area: cli
created: 2026-12-26
raised-by: human
owner: loop-implementer
branch: 2026-12-26-stopped-wait-says-the-job-goes-on
rejections: 0
---

## Problem

An agent stopped its call, took the job for ended, and the job held its group for 33 minutes. A `run` or `wait` that is stopped ends
without a word, although the job goes on (`docs/features/run.md`, "Errors"). The human chose on 2026-12-26 that it says so
(`docs/decisions/2026-12-26-answers-to-the-review-pack-of-milestone-2.md`).

## Acceptance criteria

- [ ] On TERM, INT and HUP, `run` and `wait` print one line on stderr:
      `qrun: stopped waiting; task 12 goes on: qrun wait 12 prints its result, qrun cancel 12 ends it`
- [ ] They then end by the same signal, so that a shell still sees 143, 130 or 129. The job is not touched.
- [ ] A signal that was ignored when `qrun` started (`nohup`) stays ignored.
- [ ] Writing the line cannot keep the process alive: with a full pipe that nobody reads, it still ends at once.
- [ ] Before there is a task to name, a signal ends the command as it does today, without the line.
- [ ] A `run` or `wait` that is not stopped prints nothing more than before.
- [ ] `docs/features/run.md` and `docs/features/submit-wait.md` describe it, and name a test for each statement. The tests of the
      signals fail on the commit before the change.

## Notes

- `docs/research/2026-12-25-a-job-nobody-waits-for.md`, "Option 2 in detail": tried there with a script around `qrun run`, not
  built. KILL cannot be caught. If the job ends in the same moment, the line is still right, because `qrun wait 12` has the result.
- `docs/knowledge.md`, "Tell an agent, or a person, what they cannot see".
- `2026-12-24-gemini-cli-wait-and-status.md` changes the same loop, `wait_for` in `src/cmd.rs`.

## Log

- 2026-12-26: filed from the human's yes to the ideas in the review pack of milestone 2.
