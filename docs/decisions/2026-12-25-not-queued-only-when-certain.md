# `run` and `submit` say `not queued` only when it is certain that the job has not run and will not

| Field | Value |
|---|---|
| Date | 2026-12-25 |
| Made by | agent |
| Ticket | 2026-12-25-refused-removal-is-taken-for-gone.md |
| Status | to review; the second point under "Consequences", about a daemon that dies before it answers, is overturned by 2026-12-25-doubt-about-a-job-is-kept.md |

## Decision

When the daemon has a new task but could not save it, the command stashes the task for 10 seconds and removes
it, as before ([decision](2026-12-25-cancel-has-the-queue-saved-first.md), point 3). New is what it believes:

1. **After the removal it looks again**, whatever the daemon answered. A task that has started or ended, and is in the
   queue file, is queued like any other: its id is printed and the command goes on.
2. **A task that is gone never ran** if the time until which it was held is not over yet. The command reads that
   time from the daemon, and compares it with the clock just before the removal and after it.
3. **It will not run either** if the queue file does not have it, or if the daemon can save the queue now.
4. **A removal without an answer is repeated.** The task does not count as queued because it is still there: the
   daemon may still get to the first request.
5. **Otherwise the command says that it does not know**: `qrun: the job may have run, or may run later ...`, exit
   125. It does not queue the job again, which could then run twice.
6. **When the answer to the queueing itself is lost** and the daemon has the task, the queue has to be saved
   before the id is printed. If it cannot be, the task is taken back too.

This corrects a claim in the older record: "10 seconds is what the two requests up to the removal can take at
most". The client waits up to 5 seconds twice for each request, once for the version and once for the answer,
and a command can be stopped for any time in between. No length of the hold is enough, so nothing relies on it.

## Why

- Priority 1 in [goals](../goals.md), correctness: `not queued` is a promise that the job never runs, and an id is
  a promise that it does.
- 2: pueue removes a task that has ended as well, and answers as for one that never ran. pueue starts a held task
  only once its time is over, by the clock of the same machine.
- 3: any other change in the daemon saves the whole queue, and so the refused task too. The next daemon would run it.

## Alternatives considered

- **A longer hold**: it only makes the fault rarer, and a command that dies leaves its job waiting for longer.
- **Lock the task**, as `pueue edit` does: it could then neither start nor end before its removal. But a command
  that dies would leave a task that never starts.
- **Queue the job again when the daemon was lost**, as before: the first one may have started, and died with the
  daemon that could not save that.

## Consequences

- Left: a `run` or `submit` that is held up for the rest of the 10 seconds between its last look at the clock and
  the removal in the daemon may lose the result of a job that has run. It then says point 5, not `not queued`.
- Left: if the daemon dies before it answers a request to queue a job, and the next one does not have the job, the
  command queues it, as [daemon](../features/daemon.md) says. That the first daemon had started it by then without
  saving that is not noticed.
- A clock that is set back during these requests can deceive the comparison.
- `held_until` of a task can serve `cancel` in the same way: a task that is gone before that time did not run.
- Updated: [daemon](../features/daemon.md).
