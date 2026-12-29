# Task ids are numbers of qrun's own, counted up in a file beside the queue

| Field | Value |
|---|---|
| Date | 2026-12-24 |
| Made by | agent |
| Ticket | 2026-12-24-id-names-another-job.md |
| Status | accepted; the consequence about a deleted lock file is overturned by 2026-12-29-commands-lock-the-daemons-directory-too.md (it lets no second process in any more) |

## Decision

- The id of a task is a number that qrun gives it. Every command prints and takes it, and the
  saved files are named by it. pueue's own id is used only in requests to the daemon.
- The number is the first word of the task's label in pueue: `12 qrun-PID-TIME`.
- A new number is one more than the highest of: the number in the file `last-id`, the ids of
  the live tasks, the ids of the saved files. It is picked and written to `last-id` under
  the lock that `queue` holds, before the task is added.
- `last-id` lives in the daemon's directory, not in the cache.
- A task that has no number in its label goes by its id in pueue. (Changed by
  [a later decision](2026-12-24-ids-of-tasks-qrun-did-not-queue.md): plus 1000000000.)

## Why

The human set the rule ([decision](2026-12-24-own-job-numbers-in-milestone-1.md)): an id that was
printed never means another job while the first one's result is kept. The rest follows from
priority 1 in [goals](../goals.md), correctness, and then priority 3, simplicity:

- **Two processes at once**: they queue one after the other, because of the lock.
- **Cancelled while queued, collected by an attached `run`, daemon restarted**: the number
  does not depend on what pueue holds, and pueue keeps the label with the queue.
- **The cache is cleared**, which people and clean-up tools do: `last-id` is still there. An id
  whose result went with the cache answers `task ID is gone`, not with another job's result.
- **The daemon's directory is deleted**: the saved files still say which ids were used.
- **Both are deleted**: the numbers start again, above any live task.

## Alternatives considered

- No file, only the highest of the live tasks and the saved files: a few lines less, and
  enough for the rule as worded. After a cleared cache an agent's old id would then come to
  mean another agent's job, for `cancel` too.
- `last-id` in the cache: a cleared cache would take it along with the saved results.
- Only the file: deleting it would give a live task's id to a second one.
- Leaving the newest task in the daemon, so that pueue counts on: a cancelled queued task
  has to be removed, and its id comes back.
- A random or time-based id: needs no memory, but is longer in every line an agent reads.

## Consequences

- If `last-id` cannot be written, nothing is queued: one line, exit 125.
- A number can be skipped, when a daemon goes away while a task is added.
- An id that was printed for a job that was never collected can come back if the daemon's
  directory, and with it the job, is deleted.
- Deleting the lock file in the very moment in which a task is queued lets a second process in,
  and the two could pick the same number. The lock has that weakness for dedupe as well.
- Updated: [architecture](../architecture.md) ("Task identity"), [log](../features/log.md),
  [submit and wait](../features/submit-wait.md), [status](../features/status.md),
  [cancel](../features/cancel.md).
