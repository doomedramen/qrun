# A job that never started has a reason and no log, and a lost exit code is 125

| Field | Value |
|---|---|
| Date | 2026-12-24 |
| Made by | agent |
| Ticket | 2026-12-24-job-that-never-started.md |
| Status | to review; the word `error` in point 4 is overturned by 2026-12-24-results-the-queue-file-lacks.md (it is `result unknown`; exit 125 stays) |

## Decision

[Details of milestone 2](2026-12-24-milestone-2-details.md), point 4, set the word and the exit code:
`not started (exit 125)`. This settles the rest.

1. The reason is one line of qrun's own, on stdout, in the place of the header and the output:
   `qrun: task 12 cannot start in DIR: No such file or directory`. pueue's text is not shown.
2. The job has no log, as a task that was cancelled before it ran has none. The reason is saved as
   `reason` in the `.json`, so that a later `wait` prints the same lines. `log ID` answers
   `no log for task ID`, also before the result is collected.
3. A task that pueue does not start because one it depends on has failed counts as not started too. qrun
   never queues such a task, somebody else's pueue might.
4. A job that ran, but of which pueue could not learn how it ended, keeps the word `error`. Its exit code is
   125 and no longer 1.

## Why

- 1: priority 2, small output. pueue's text is two lines, names pueue's own number for the task, which
  is not the one qrun gave it, and advises to check the command, which is not what is wrong.
- 2: the job printed nothing. A log with a text that is not the job's would say otherwise.
- 4: priority 1, correctness. Exit 1 says that the job failed, and nobody knows that. In the
  [architecture](../architecture.md) 125 stands for what is not the job's own code.

## Alternatives considered

- For 1, the reason on stderr: an agent that keeps only stdout would see `not started` without a reason.
- For 2, a log that holds the reason: the report would need the header `qrun: 1 line`, and the line would
  look like output of the job.
- For 4, the word `not started`: untrue, the job may have done all of its work.

## Consequences

The `.json` has one more field. In a result saved by an older qrun it is missing, which counts as null.
