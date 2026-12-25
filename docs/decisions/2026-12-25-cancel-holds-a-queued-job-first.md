# `cancel` holds a queued job before it removes it, and says `cancelled` only if the hold was not over

| Field | Value |
|---|---|
| Date | 2026-12-25 |
| Made by | agent |
| Ticket | 2026-12-25-cancel-says-cancelled-of-a-job-that-ran.md |
| Status | to review |

## Decision

1. **`cancel` stashes a queued task for 10 seconds, looks at it again and then removes it**, as `run` and `submit` do
   with a job that they take back ([decision](2026-12-25-not-queued-only-when-certain.md)). If it has started or ended
   by then, it is treated as a running or a finished task and keeps its result.
2. **It says `cancelled` only if the 10 seconds were not over** when the task was gone. Otherwise the job may have
   run: `qrun: task 12 may have run, or may run later ...`, exit 125, and the saved result `cancelled` is deleted.
3. **What can be refused is asked first**: whether the queue and the result can be saved. If the removal is refused
   after that, `cancel` puts the task back into the queue at once.
4. **If `cancel` dies in between**, the daemon puts the task back into the queue when the 10 seconds are over.

## Why

- Priority 1 in [goals](../goals.md), correctness. pueue removes a task that has ended as well, with its output, and
  answers as for one that never ran.
- One way for both commands. pueue has no removal that depends on the state of the task.
- In both 3 and 4 the task keeps its place: pueue starts the queued tasks of a group in the order of their ids.

## Alternatives considered

- **A shorter hold**: a job of a `cancel` that died would be back sooner. But the client waits up to 5 seconds
  for an answer, and a removal that is answered after the hold is over leaves a job of which nothing is known.
- **Lock the task**, as `pueue edit` does: if `cancel` dies, the job never starts.
- **Save the result only after the removal**: a waiter could find neither the task nor a result
  ([decision](2026-12-24-milestone-1-details.md)).

## Consequences

- While a job is held, a place in its group that becomes free goes to the job behind it. That takes some
  milliseconds, or up to 10 seconds if `cancel` is killed or stopped just then.
- A job that was put back counts the time that it waited from then on.
- Left: a `cancel` that is held up for the rest of the 10 seconds between its last look at the clock and the removal
  in the daemon may lose the result of a job that has run. It then says point 2. Until it has deleted the
  result `cancelled`, a `run` or `wait` may read it; if `cancel` is killed just then, the result stays.
- A clock that is set back during these requests can deceive the comparison.
- Two more short requests for each `cancel` of a queued job. They work with the daemon of an older qrun.
- Updated: [cancel](../features/cancel.md).
