# `cancel` has the daemon save its queue first, and a job that is taken back is held for 10 seconds only

| Field | Value |
|---|---|
| Date | 2026-12-25 |
| Made by | agent |
| Ticket | 2026-12-24-cancel-while-queue-cannot-be-saved.md |
| Status | to review; what it says about the 10 seconds under "Why" is overturned by 2026-12-25-not-queued-only-when-certain.md |

## Decision

1. **Before `cancel` removes a queued task**, it asks the daemon to save its queue. If the daemon cannot, the
   task stays queued: one line, exit 125. The request is the removal of no task, after which pueue saves as
   after any other.
2. **If the removal itself is then not saved**, `cancel` does not say `cancelled`. It says that the task is
   cancelled but may run if the daemon ends before it can save, exit 125, and deletes the result `cancelled`.
3. **A job that the daemon refused** is stashed for 10 seconds, no longer for ever, before it is removed. If the
   command dies in between, the daemon queues the job again by itself.
4. **When the log of a cancelled job cannot be saved**, `cancel` names the jobs left all the same. **When the
   daemon is lost for good after `cancelled task ID`**, a note names them without their state, exit 0.

## Why

- Priority 1 in [goals](../goals.md), correctness: a job that was reported as cancelled must not run.
- 1 and 2 need nothing from the next daemon, which an older qrun may start, nor from the daemon that runs. A
  daemon that cannot save ends as soon as any job starts or ends, so a task that is removed only in its memory is
  likely to come back.
- 1 is what `cancel` does already when it cannot save the result, and what `run` does when it cannot queue.
- 2: a `run` or `wait` would read that result and report `cancelled` for a job that may still run. This is not the
  case of [a lost daemon](2026-12-24-cancelled-result-of-lost-daemon.md), where the result stays: there the next
  daemon is asked first, and the result is read only if it does not have the task.
- 3 works with a running daemon of an older qrun as well. 10 seconds is what the two requests up to the
  removal can take at most, as the client waits 5 seconds for each answer.

## Alternatives considered

- **Whoever starts the next daemon removes the queued tasks that have a saved result `cancelled`**: an older qrun
  would not, and it may be the one that starts the daemon. The result may also be gone, as it lies in the cache.
- **Only the line of point 2, without point 1**: every waiter would have to be told that nothing is certain, and
  the job would probably run in the end.
- **Remove a refused job without stashing it**: the removal could come after the job has started and ended, and
  would delete its result ([decision](2026-12-24-results-the-queue-file-lacks.md), point 5, which otherwise stands).
- **`run` starts a stashed task that it would attach to**: it cannot tell one that was left behind from one that
  somebody has stashed with pueue on purpose, and an older `run` would still wait for ever.

## Consequences

- One more short request for each `cancel`.
- If the queue still cannot be saved when the 10 seconds of point 3 are over, the daemon ends, as it does when any
  job starts then.
- Updated: [cancel](../features/cancel.md), [daemon](../features/daemon.md).
