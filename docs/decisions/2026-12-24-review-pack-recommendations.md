# All eight recommendations of the review pack of milestone 1 are taken

| Field | Value |
|---|---|
| Date | 2026-12-24 |
| Made by | human |
| Ticket | (review pack of milestone 1) |
| Status | accepted; the words of point 2 are changed by 2026-12-30-the-note-says-what-a-job-may-miss.md (the job may miss edits made since it started; that it sees none was not true) |

## Decision

The human answered "Yes to all" to the eight questions under "Needs your decision" in the
[review pack](../../milestones/1-agreed-behaviour/REPORT.md):

1. The "do not poll" line of `status` also says how busy the queue is
   ([status](../features/status.md), "A repeated check").
2. An agent that repeats a command is told how long the job it attaches to has been running, and that
   this job does not see later changes ([run](../features/run.md), "Dedupe").
3. Whatever a finished job leaves running is ended with it, unless it detached itself
   ([daemon](../features/daemon.md), "What a job leaves running").
4. qrun points to a finished result that nobody has read ([run](../features/run.md), "A result nobody
   has read").
5. The note at queueing says how many jobs are ahead ([run](../features/run.md), "Behaviour").
6. The path of the log is printed once, in the result line, not also in the header
   ([run](../features/run.md), "Output").
7. The text that people paste for their agents explains how to let qrun out of a sandbox
   ([knowledge](../knowledge.md), "Harness-neutral instructions").
8. Whether the daemon can refuse callers that are inside a sandbox is studied. The result goes back to
   the human before anything is built.

1 to 6 and 8 belong to milestone 2, 7 to milestone 3.

## Why

Each was a recommendation from a finding in [research](../research/README.md); the review pack gives the
reason for each in a sentence.

## Alternatives considered

- For 2: attach only to a job that is still queued, or compare the environment as well. The first runs
  the same request twice; with the second, dedupe would hardly ever apply.
- For 3: let the next job wait for what is left, as `flock` and `nq` do. One forgotten server would then
  stop the queue.
- For 1: name `--json` as the way out, or compare only with calls of the same agent.

## Consequences

- 1 changes the line in [the decision on the repeated check](2026-12-24-status-repeat-check.md), not the
  rule when it is printed.
- 3 overturns the last part of [the decision on a dead daemon's
  jobs](2026-12-24-end-jobs-of-a-dead-daemon.md), "What a job that had ended left behind".
- Details that the answers leave open: [notes](2026-12-24-details-of-the-notes.md) and
  [what a job leaves running](2026-12-24-how-a-finished-job-is-cleaned-up.md).
