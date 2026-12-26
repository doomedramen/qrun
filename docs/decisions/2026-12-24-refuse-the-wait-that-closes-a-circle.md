# Of jobs that would wait for each other for ever, the last to wait is refused

| Field | Value |
|---|---|
| Date | 2026-12-24 |
| Made by | agent |
| Ticket | 2026-12-24-two-jobs-wait-for-each-other.md |
| Status | to review; "Nobody is refused by a guess" and "The refused command may run without qrun" under "Why" are overturned by 2026-12-24-what-a-refused-command-is-told.md (a job can be refused although nobody would have waited for ever, and a command that is already a task is not to be run again) |

## Decision

A `run` or `wait` inside a job that would close a circle of jobs waiting for each other prints one line
and exits 125, and nothing is queued ([run](../features/run.md), "Two jobs that wait for each other").
To know who waits for whom, each `run` and `wait` inside a job keeps a locked file while it waits
([architecture](../architecture.md), "Inside a job").

## Why

- It extends point 3 of [the details of milestone 2](2026-12-24-milestone-2-details.md), which refuses a
  job that waits for its own place: "A refusal can be read and acted on; a job that waits for itself stops
  the queue." Here two groups stop.
- Priority 1 in [goals](../goals.md), correctness, before priority 3, simplicity. The fault is rare, but
  the rule is small: one module, and one file for each wait inside a job.
- Nobody is refused by a guess. Whether a place gets free is worked out from the limits and from the waits
  that go on, and a wait ends with its process, because the lock on its file does.
- The refused command may run without qrun: the job in its way stands still until this one has ended.

## Alternatives considered

- Only advise against it in the README. Then a machine that nobody watches stands still, and nothing says
  why.
- Refuse every `run` in another group from inside a job. It would hit jobs that work today.
- Refuse only after both have stood still for some time. It needs a time to choose, and gives the same
  answer later.
- Note the wait in the daemon. pueue has no place for it, and a killed waiter would leave its note behind.

## Consequences

- A `run` in the background of a job counts as a wait of that job, as it already does for the job's own
  group. A job that would have ended without waiting for it can therefore cause a refusal that was not
  needed.
- Which of the jobs is refused depends on which one waits last, so the same two scripts can end differently
  from one time to the next. The line in the log of the job says what happened.
- Circles that are not noticed are listed in [run](../features/run.md).
