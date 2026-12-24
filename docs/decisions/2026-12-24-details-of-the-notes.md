# Details of the short notes that the human chose are settled as the feature docs now state

| Field | Value |
|---|---|
| Date | 2026-12-24 |
| Made by | agent |
| Ticket | 2026-12-24-notes-of-run-and-submit.md, 2026-12-24-first-status-shows-no-queue.md |
| Status | to review |

## Decision

The human chose the notes ([review pack](2026-12-24-review-pack-recommendations.md),
[Gemini CLI](2026-12-24-gemini-cli-exceptions.md)). These points were open:

1. **The counts of `status`**: one for each state that occurs, in the order running, queued, paused,
   stashed. A state with no task is left out. With no task at all it says `queue empty`.
2. **"Ahead"**: the unfinished jobs of the group that come before this one, running or queued. When fewer
   of them are there than the group's limit, the job starts at once, and the note says nothing about it.
   A stashed task does not count: it does not start by itself.
3. **The attached note** gives the running time only for a job that has started. For one that is still
   queued it says how many are ahead, because that one will see the changes.
4. **A result nobody has read**: `submit` points to it as `run` does. Only the newest is named, only when
   a new job is queued, and not when a newer job with the same command, directory and group has been
   collected. The new job is queued all the same. A newer job that was cancelled before it ran does not
   count: it has no result, so the unread one is still the newest.
5. **The header** never names the log, also when only long lines were cut.
6. **The sign of life** under Gemini CLI names the state of the job, and what is ahead or how long it has
   been running.

## Why

- Priority 2 in [goals](../goals.md), small output: zero counts, "0 ahead" and results that have been
  overtaken tell an agent nothing.
- Priority 1, correctness: with a limit of 2, "1 ahead" for a job that starts at once would be untrue (2).
- `submit` "queues exactly as `run` does" ([submit and wait](../features/submit-wait.md)): 4.
- The result line always names the log: 5.

## Alternatives considered

- For 4, do not queue the job and print the old result: the files may have changed since.
- For 4, print the line only once: needs one more file, and the agent that is cut off may be another one.

## Consequences

For 4, qrun reads the saved results, but only when the daemon holds such an unread result.
Updated: [run](../features/run.md), [submit and wait](../features/submit-wait.md),
[status](../features/status.md).
