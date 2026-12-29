# Saved results are named by creation time in UTC, to the microsecond

| Field | Value |
|---|---|
| Date | 2026-12-24 |
| Made by | agent |
| Ticket | 2026-12-24-saved-result-line.md |
| Status | accepted; "They are pruned after 7 days like the rest" is overturned by 2026-12-29-only-files-with-a-name-of-qrun-are-deleted.md: files with a name of the old form stay |

## Decision

- The files of a collected task are named `YYYYMMDD-HHMMSS.UUUUUUZ-ID` plus `.log` or
  `.json`, from the task's creation time in UTC. It was the local time, in whole seconds.
- `created_at` in the `.json` is in UTC too.
- Files with a name of the old form are not read. They are pruned after 7 days like the rest.
- What people read stays in local time: the "saved result" line.

## Why

- Priority 1, correctness. The name in local time depended on the `TZ` of whoever collected
  the task, so another waiter could miss the result, and "newest" went wrong with it
  ([research](../research/2026-12-24-one-id-two-jobs.md), parts 2 and 3). In whole seconds,
  a task with a reused id replaced the files of the one before.
- The ticket allows a name that is no longer in local time.
- A name of the old form can sort after a newer one of the new form (by up to 14 hours), and
  `wait` would then give an older task's result. No qrun with the old names was released.

## Alternatives considered

- Milliseconds, which the ticket gives as an example: a few exchanges over a socket on one
  machine could fit in one. Microseconds are the resolution of the clock on macOS.
- Taking "newest" from `created_at` in each `.json`: it reads every file of the id, and a
  `.log` whose `.json` is missing has no time.
- The local time with its offset in the name: still differs between callers.

## Consequences

[log](../features/log.md), [architecture](../architecture.md) and the README name the new
form. Results saved by a development build from before this change are not found.
