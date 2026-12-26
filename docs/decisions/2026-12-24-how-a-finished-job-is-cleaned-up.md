# What a finished job leaves in its process group is killed at once, and before its place is used again

| Field | Value |
|---|---|
| Date | 2026-12-24 |
| Made by | agent |
| Ticket | 2026-12-24-end-what-a-finished-job-leaves.md |
| Status | to review; "What", and that all that has left the process group goes on, are overturned by 2026-12-24-which-processes-belong-to-a-job.md (what a live process of the group has started is ended too, unless it has a session of its own), and "When the daemon dies" by 2026-12-25-a-finished-job-is-cleaned-up-as-pueue-notes-its-end.md (a job whose result was noted keeps it, and what cannot be ended then holds up nothing); the 3 seconds under "What cannot be ended" are changed by 2026-12-26-a-process-of-another-user-can-be-the-jobs-on-macos.md, point 4 (jobs that end together share them) |

## Decision

The human chose that whatever a finished job leaves running is ended with it, unless it detached itself
([decision](2026-12-24-review-pack-recommendations.md), 3). In detail:

- **When**: as soon as the job's first process has ended, whatever its exit code, and also when no other
  job waits. The next job that takes its place in the group does not start before those processes are gone.
- **What**: the live processes of the job's process group, the same ones that `cancel` ends.
- **How**: SIGKILL, as `cancel` does. No warning and no time to clean up.
- **The result of the job** stays that of its first process. Nothing is printed about what was ended.
- **What has left the process group** (`setsid`, or a background process of a shell with `set -m`) is not
  ended and holds nothing up. That is how a job starts something on purpose that outlives it. `nohup`
  and `&` alone do not leave the group.
- **What cannot be ended** within 3 seconds, for example a program that runs as another user, is left
  alone. The next job then starts, one line in the daemon's log names the process group, and no later
  daemon waits for it.
- **When the daemon dies** between the end of a job and this, the next daemon does it, by the rules for
  the job that was running.

## Why

- Priority 1 in [goals](../goals.md), correctness: a server that runs on beside the next benchmark makes
  its result wrong. That is why the next job waits those few milliseconds.
- "As `cancel` does" keeps one meaning of "the processes of a job" everywhere
  ([daemon](../features/daemon.md), "After a crash").
- The human turned to ending because one forgotten server must not stop the queue. So a process that
  cannot be ended does not stop it either. After a crash that is different: there the job itself may still
  be running.

## Alternatives considered

- SIGTERM first, then SIGKILL: every job that leaves something would hold up the queue for the time of
  grace, and `cancel` does not do it.
- End the processes that left the group as well (on Linux by the unit's or container's process list):
  a job could then start nothing on purpose, and `cancel` would mean something else.
- Say in the report that something was ended: one more line for every agent. Left out for small output.

## Consequences

- Overturns, in [the decision on a dead daemon's jobs](2026-12-24-end-jobs-of-a-dead-daemon.md), "What a
  job that had ended left behind is not touched, and nobody waits for it", and the reason given there
  against ending everything that is recorded.
- A job that starts a server with `&` for later use no longer works. The README says how to detach it.
- pueue takes the end of a job and starts the next one in the same step, with nothing of qrun in between.
  The ticket names a way to keep the promise all the same.
- Updated: [daemon](../features/daemon.md), [run](../features/run.md).
