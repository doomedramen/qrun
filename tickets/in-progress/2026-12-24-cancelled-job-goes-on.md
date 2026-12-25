---
title: End all of a cancelled job, also what `timeout` or cargo-nextest started
status: in-progress
milestone: 2. Hardened
priority: P1
area: daemon
created: 2026-12-24
raised-by: agent
owner: loop-implementer
branch: 2026-12-24-cancelled-job-goes-on
rejections: 1
---

## Problem

`cancel` kills the process group of a job. `timeout` below a shell, and `cargo nextest` for each test, put what
they start into a process group of its own. After `cancel` has printed `cancelled task ID`, that part goes on, and
the next job of the group runs beside it. The same happens when the daemon is killed or stopped and the job is
reported as killed. `docs/goals.md` lists this under "Must never happen" (overlap past the limit).

Steps to see it, with a `QRUN_HOME` of your own:

```
qrun submit -- sh -c 'timeout 20 sh -c "while :; do date; sleep 1; done" >> /tmp/times; true'
qrun submit -- sh -c 'for i in 1 2 3; do echo next; sleep 1; done >> /tmp/times'
sleep 2; qrun cancel 0; qrun wait 1; cat /tmp/times
```

The dates go on between the lines `next`. Evidence, also for nextest and for a daemon that died:
`docs/research/2026-12-24-cancelled-job-goes-on.md`.

## Acceptance criteria

- [ ] It is decided, by the procedure in `docs/decisions/README.md`, which processes belong to a job that is
      cancelled or killed, and what happens to one that the job detached on purpose (`setsid`, `set -m`).
- [ ] After `cancel` of a running job, nothing that `timeout` or a tool like nextest started for it is alive when
      the next job of the group starts.
- [ ] The same after the daemon was ended with SIGKILL and with SIGTERM. If that cannot be promised for one
      of them, `docs/features/daemon.md` says so.
- [ ] No process is signalled that is not known to come from this job: not another job that runs beside it, not
      a job that it queued with qrun, not a daemon that a qrun inside it started.
- [ ] `docs/features/cancel.md` and `docs/features/daemon.md` ("What a job leaves running", "After a crash") say what
      is ended.
- [ ] Each behaviour has a test that fails on the commit before the change. The tests need neither `timeout` nor
      nextest: `set -m` in a script for `sh`, with a `wait`, gives a process a group of its own.

## Notes

- A way that worked by hand is in the finding: stop the job's group, collect the descendants of its first process,
  kill them, then cancel.
- `docs/decisions/2026-12-24-end-jobs-of-a-dead-daemon.md` ("A job that leaves its process group is not ended") and
  `docs/decisions/2026-12-24-how-a-finished-job-is-cleaned-up.md` go by the process group. The human chose that what a
  job leaves is ended "unless it detached itself".
- `2026-12-24-end-what-a-finished-job-leaves.md` changes the same code (`src/jobs.rs`). Do not work on both at once.

## Question

Rejected in three reviews, so the loop stops here. Should this ticket get one more round?

What the first two reviews found holds now: forking jobs end with `cancel`, SIGTERM and
SIGKILL, a process of root that is left after a crash is named and waited for, and what a
job has detached goes on.

Left, on macOS only: the last pass of `kill` in `src/tree.rs`
(`for m in rest.iter().rev() { end(m) }`) also takes group leaders that have ended, and
sends SIGKILL to their whole group without asking whether it is in the job's session. So a
detached session whose leader has ended without being collected is killed, if the job also
has a process that refuses signals (`sudo`), and, by reading, if the time limit is up. Rare,
but `main` leaves such a process alone.

1. **One more round** (recommended): `.filter(|m| lives(&m.process))` in that loop, a test
   for it, and the comment on group signals in `src/jobs.rs` corrected; then a fourth
   review. The reviewer's tests pass with that line.
2. **Set it aside**: the branch stays, and `cancel` keeps the gap that this ticket
   describes. `end-what-a-finished-job-leaves` then needs its own way to find what belongs
   to a job.

**Answer** (the human, 2026-12-25): option 1, one more round.

## Log

- 2026-12-24: filed from the research turn on races and identity.
- 2026-12-24 (orchestrator): area `daemon` instead of `queue`: it changes `src/jobs.rs`, as the other tickets of that area do.
- 2026-12-25 (orchestrator): reopened: the human chose one more round, with the one-line fix, a test and the comment. The work so far is on the branch of the same name.
- 2026-12-25 (orchestrator): fourth review: reject, for one reason. `end_rest` in `src/cmd.rs` checks its deadline of 500 ms before it uses the job it has already found. If that `Status` answer takes longer, `cancel` leaves the job's other process groups alone, prints `cancelled task ID`, and their work goes on beside the next job (criterion 2; 4 of 4 with that answer delayed by 0.7 s). Everything else held.
