# What a job has started is ended with it, unless it has a session of its own

| Field | Value |
|---|---|
| Date | 2026-12-24 |
| Made by | agent |
| Ticket | 2026-12-24-cancelled-job-goes-on.md |
| Status | to review; the order under "How", and what is killed of a job that cannot be ended as a whole, are overturned by 2026-12-25-a-job-is-ended-from-the-outside-in.md |

## Decision

**The processes of a job** are, at the moment when it is ended:

1. those of its process group;
2. what a process of the job has started, as long as the one that started it lives;
3. those of every process group that a process of the job leads.

A process that has a session of its own (`setsid`) is not one of them, nor is anything below it.

This holds whenever a job is ended: by `cancel`, by a daemon that stops, by the next daemon after a crash,
and for what a finished job leaves (`2026-12-24-end-what-a-finished-job-leaves.md`).

**What a job detached on purpose:**

- With `setsid` it lives on, in every case.
- With `set -m; CMD &` it lives on once the process that started it has ended. So it outlives a job that ends
  by itself. If the job is cancelled or killed before that, it is ended. `set -m; (CMD &)` detaches at once,
  because the shell in the brackets ends right away.

**How**: all of them get SIGSTOP, until a new look finds none that runs and none that is new. One that was found
and is gone before its signal counts as new, because it may have started another one just before. Then all
but the job's first process get SIGKILL, each one once those that were found through it are gone, and at last the
first one with its process group.

Where a process of the job leads a process group, the whole group gets both signals as well. That reaches
a process that starts the next one and ends, over and over, which can be gone at every look. The job's own
group is left out, because its first process ends last, and so is the group of the `cancel` itself. So is a group
in another session: its leader can be a child of the job that has ended and was never collected (`setsid CMD &`, where
CMD ends and leaves something). A group lies in one session. Linux tells it for a leader that has ended; macOS
does not, so there it is asked of the live processes of the group.
SIGKILL goes to a group only while its leader lives. What belongs to the job in the group of one that has ended was found by
then, and is killed one by one.

**What is stopped is ended.** After a signal to a group there is always another look, which finds what the signal has
stopped, also if the leader has been collected meanwhile or the job has ended by itself.

**Who does it**:

- `cancel`: the command itself, before it asks the daemon to kill the job. It finds the job by its record. One that has
  none after 0.5 seconds is stopped by the daemon (pueue's pause) and looked for once more. If there still is no
  record, it has not started its command, and the kill of its process group is enough.
- When the daemon stops, on SIGTERM or because it cannot save the queue: the daemon, right before pueue kills
  the process groups. pueue logs a line at that moment, which qrun already follows for the results.
- After a crash: the next daemon, by the records of the jobs.

**No other process is signalled.** Each one is known by its number and the time of its start. Right before
it gets a signal, both are read again, and so is the link by which it was found. The job's first process has
to be a child of the live daemon, or after a crash to fit the record as before. What cannot be confirmed gets no
signal. A whole group gets one only right after its leader was found to be the same process, still leading it: as
long as the leader has not been collected by its parent, no other group can have that number.

**What cannot be ended**, a program of another user for example: `cancel` and a daemon that stops go on
without it, the latter with a line in its log. After a crash no job starts, as for the job itself, and the line
that is printed names the process. For that, those that it was found through are not killed but stay stopped, so
the next command finds it again, and so on until it is gone. Then the rest of the job is ended. If one of those has
ended itself, what has started it stays too, because it would be collected otherwise. What the next command
could not find again is killed.

## Why

- Priority 1 in [goals](../goals.md), correctness: jobs must not overlap. `timeout` below a shell and
  cargo-nextest use process groups of their own for their work, and nobody asked for that work to go on.
- `timeout` and `set -m` do the same thing to a process, so the two cannot be told apart. The safe side is to
  end it while the job is being ended.
- The human chose that what a job leaves is ended "unless it detached itself"
  ([decision](2026-12-24-review-pack-recommendations.md), 3). `setsid` is that, and is the documented way.
- On Linux without systemd, `qrun` inside a job starts the daemon of another `QRUN_HOME` in a session of its own. While it
  starts, it is below the job ([decision](2026-12-25-a-parent-for-a-daemon-that-starts.md)). The rule leaves that daemon
  and its jobs alone, with nothing special for it. A job that was queued with qrun is a child of the daemon, not of the
  job that queued it.
- SIGSTOP first, because a process that runs can start another one between the look and the kill. It
  also keeps numbers from changing hands: a child that ends keeps its number until its parent has read
  the exit code, and a stopped parent does not.
- The first process last, because the others are found through it. A command or daemon that is cut off in
  between can be followed by another try.

## Alternatives considered

- **End also what has a session of its own.** It would end a daemon of another `QRUN_HOME`, and leave a job no
  way to detach something.
- **Leave every process group but the job's alone, as before.** This is the fault.
- **Find the processes by a variable in their environment.** macOS hides the environment of the system's own
  programs, `/usr/bin/timeout` among them.
- **By the coalition, a cgroup or the session.** All jobs of a daemon share one, so a job beside the
  cancelled one could not be told apart. A cgroup for each job needs systemd or root.
- **Let the daemon do it for `cancel` too.** pueue kills a single task without a word before it, so there is
  no place for it. As the command does it, it also works with the daemon of an older qrun.
- **SIGTERM first.** `timeout` would pass it on, nextest too, but a program can ignore it, and `cancel` would
  have to wait.

## Consequences

- `cancel` by an older qrun ends the process group only, also with a newer daemon. An older daemon
  that is stopped with SIGTERM does so too.
- Not found, and so not ended: a process outside the job's groups whose parent has ended while nothing of the
  job leads its group. That is what a program does that makes itself a daemon. After a crash of qrun's daemon
  this is also the case for what `timeout` runs, if the job's own processes have ended before the next command.
- Something that a tool gives a session of its own without being asked, as some do for browsers that they
  start, goes on after `cancel`, as before.
- Between the last look at a process and the signal there are some microseconds. For a process whose parent is
  stopped the number cannot change hands in them. For one whose parent has ended it could, if it ended just
  then and the system had come round to that very number. The signal to a process group has the same gap: it
  would hit another group only if in these microseconds the leader and all others in the group ended, the
  leader was collected, and its number was given out again to a process that leads a group.
- If the leader of a group ends in the moment between the look and the signal, those in its group whose parent has
  ended too can no longer be confirmed. They get no signal and go on. The safe side was taken here: nothing shows any
  more that the number still means the job's group. Once the group has got its SIGSTOP this is different: they are
  ended, unless a new process has the number.
- If the list of the processes cannot be read any more after the first SIGSTOP, it is tried again until the time is up.
  Then what was found so far is ended. What only the signal to a group has reached would stay stopped.
- On Linux, a parent in `vfork` waits for its child in a way that no signal interrupts (state D). It is not waited
  for: it takes the SIGSTOP before it can start anything. A process whose first thread has ended is
  shown as a zombie while its other threads run; it counts as ended only when they are gone too.
- A daemon that stops gives all of its jobs 3 seconds together, and each one its share of what is left, so that
  one job cannot use up the time of the others.
- `cancel` holds back SIGINT, SIGTERM, SIGHUP, SIGQUIT and SIGTSTP while the job is stopped. If it is killed with
  SIGKILL at that moment, the job stays stopped and keeps its place. `status` shows it as running, or as paused
  if the daemon has stopped it, and another `cancel` ends it.
- If the record of a job is there but cannot be read, `cancel` ends its process group only.
- Overturns "A job that leaves its process group is not ended; `cancel` does not end it either" in
  [the decision on a dead daemon's jobs](2026-12-24-end-jobs-of-a-dead-daemon.md), and widens "What" in
  [the one on a finished job](2026-12-24-how-a-finished-job-is-cleaned-up.md) from the process group to the
  processes above.
- Updated: [cancel](../features/cancel.md), [daemon](../features/daemon.md),
  [architecture](../architecture.md).
