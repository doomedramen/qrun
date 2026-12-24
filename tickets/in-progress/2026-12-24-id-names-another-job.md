---
title: Never let wait, log or cancel act on another job that was given the same id
status: in-progress
milestone: 1. Agreed behaviour
priority: P1
area: queue
created: 2026-12-24
raised-by: agent
owner: loop-implementer
branch: 2026-12-24-id-names-another-job
rejections: 0
blocked-by: 2026-12-24-report-cancelled-queued-task.md, 2026-12-24-saved-result-line.md
---

## Problem

pueue gives a new task the highest id it holds plus 1, and qrun removes a task once it is
collected. After the newest task is collected, the next job gets its id. `wait ID`, `log ID`
and `cancel ID` take whatever live task has that number. So an agent can get the exit code of
another agent's job, or kill it ("Must never happen" in `docs/goals.md`: wrong exit code,
lost job). `run` is not affected.

Steps to see it, with an empty queue and a private `QRUN_HOME`:

1. `qrun submit -- true` prints `0`, and `qrun wait 0` exits 0.
2. `qrun submit -- sh -c 'sleep 3; exit 9'` (another agent) prints `0` as well.
3. The first agent's `qrun wait 0` now exits 9. `qrun cancel 0` in its place kills the other
   agent's job.

The line of `2026-12-24-saved-result-line.md` does not cover this: it is printed for a saved
result only, and here the task is live.

## Acceptance criteria

- [ ] An id that `submit` or `run` has printed never comes to mean another job, for as long
      as the saved result of the first is kept (7 days): not after it was collected, by
      whomever, not after it was cancelled while queued, and not after a restart of the
      daemon.
- [ ] After the steps above, the first agent's `wait` gives its own job's result, `log` its own
      job's log, and `cancel` leaves the other job alone.
- [ ] The same when the first job was collected by a `run` that dedupe had attached to it,
      before the first `wait`.
- [ ] If what qrun remembers for this is deleted (a cleared cache), no job is lost, and the
      next id is not that of a live task.
- [ ] Each behaviour has a test that fails on the commit before the change.
- [ ] The docs that say ids are reused are put right: `docs/architecture.md` ("Task
      identity"), `docs/features/log.md`, `docs/features/submit-wait.md`,
      `docs/features/status.md`.

## Notes

- `docs/research/2026-12-24-one-id-two-jobs.md`, part 1, has the runs and two ways to fix it,
  neither tried. The one that covers every case is a number of qrun's own, from a counter that
  only goes up, carried in the task's label. Record the choice in `docs/decisions/`.
- The "saved result" line stays: the human chose it.

## Log

- 2026-12-24: filed from the research turn on races and identity. Known since the spec
  research (edge case 3) without a ticket.
- 2026-12-24: the human moved it into milestone 1
  (`docs/decisions/2026-12-24-own-job-numbers-in-milestone-1.md`).
