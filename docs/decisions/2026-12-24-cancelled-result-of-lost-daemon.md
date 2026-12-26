# If the daemon is lost in the middle of a cancel, the saved "cancelled" result stays

| Field | Value |
|---|---|
| Date | 2026-12-24 |
| Made by | agent |
| Ticket | 2026-12-24-report-cancelled-queued-task.md |
| Status | accepted; "The result is deleted only when the task is seen to be still there" is overturned by 2026-12-25-cancel-has-the-queue-saved-first.md, point 2, and 2026-12-25-cancel-holds-a-queued-job-first.md, point 2 (it is also deleted when the task is gone but that could not be saved, or when the task may have run) |

## Decision

`cancel` saves the result of a queued task and then has it removed. When the daemon goes away
before it answers, `cancel` repeats the step on a new daemon. If none can be started, it ends
with exit 2 and leaves the saved result. The result is deleted only when the task is seen to be
still there.

## Why

Priority 1 in [goals](../goals.md), correctness. Nobody knows then whether the task was removed.

- If it was, the result is true, and without it every waiter would get `task ID is gone`.
- If it was not, the result does no harm: a saved result is read only when the daemon no longer
  holds the task, and collecting the task writes over it.

## Alternatives considered

- Always deleting it: a task that was removed would look lost.

## Consequences

Updated: [cancel](../features/cancel.md) ("Details").
