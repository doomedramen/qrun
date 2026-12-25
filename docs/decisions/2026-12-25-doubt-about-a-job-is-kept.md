# `run` and `submit` say that a job may have run once a daemon was given it and is lost, and attach only to a saved job

| Field | Value |
|---|---|
| Date | 2026-12-25 |
| Made by | agent |
| Ticket | 2026-12-25-unsaved-job-when-the-daemon-stays-away.md |
| Status | to review |

## Decision

This adds to [the decision about `not queued`](2026-12-25-not-queued-only-when-certain.md).

1. **No daemon can be started or reached after one was asked to queue the job**: `qrun: the job may have run, or may
   run later ...` with the reason, exit 125. It was `the daemon is not available`, exit 2, which is still the line
   as long as no daemon was asked.
2. **A daemon that was asked is gone, and the next one does not have the job**: the job is queued again, as before.
   If that fails for any reason, the line is the one of point 1. The job is taken back all the same.
3. **A group that cannot be saved** gives `not queued: ...`, as a job does.
4. **An identical job is attached to only if it is saved.** If its label is not in the queue file, the daemon is asked
   to save its queue, as `cancel` does ([decision](2026-12-25-cancel-has-the-queue-saved-first.md)). If it cannot,
   the line is the one of point 1, without an id, and nothing is queued. That job is left alone.
5. **A queue file that cannot be read** does not count as one that has the job.

## Why

- Priority 1 in [goals](../goals.md), correctness: an id is a promise that the job runs, `not queued` one that it
  does not. Exit 2 reads like `not queued`.
- 1: the daemon ends when it cannot save that a job has started, and the next one does not start while the queue
  cannot be saved. So on a disk that stays full this is the usual end of a refused job that has started.
- 4: the job may be one that a killed command was taking back. Not `not queued`, because that job may run or
  have run.
- 4 asks nothing new of the daemon, so it works with the daemon of an older qrun. An older command still attaches
  without the question.

## Alternatives considered

- **Do not queue the job again in point 2**: a daemon that is stopped just then would make an ordinary command
  fail, and [daemon](../features/daemon.md) promises that it carries on.
- **Tell a request that never left from one without an answer**, to go on saying exit 2 for the first: the daemon
  would have to go away between two requests that follow each other at once. The line is then more careful than it
  has to be, but not wrong.
- **Have the queue saved before every attachment**: one more request for an ordinary command. The look into the
  file is enough.
- **Take back the identical job and queue it again**: it may have started, and could then run twice.

## Consequences

- An ordinary `run` or `submit` sends no more requests. One that attaches reads the queue file once.
- Left: the job of point 2 may run twice, if the daemon had started it without saving that and the next one accepts
  it. Nothing says so.
- Updated: [daemon](../features/daemon.md), [run](../features/run.md).
