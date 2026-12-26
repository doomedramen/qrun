# What a finished job leaves is ended in the moment when pueue logs its end

| Field | Value |
|---|---|
| Date | 2026-12-25 |
| Made by | agent |
| Ticket | 2026-12-24-end-what-a-finished-job-leaves.md |
| Status | to review; that a group with a process of another user is left alone on macOS is overturned by 2026-12-26-a-process-of-another-user-can-be-the-jobs-on-macos.md; the 3 seconds under "What cannot be ended" are changed by 2026-12-26-a-process-of-another-user-can-be-the-jobs-on-macos.md, point 4 (jobs that end together share them) |

## Decision

The behaviour is that of [the decision on a finished job](2026-12-24-how-a-finished-job-is-cleaned-up.md). This
is how it is built.

**When**: pueue logs `Task N finished with result: ...` after it has read the exit code of a job, and before it notes the
result, saves the queue or starts a job. The daemon already hears this line in the thread that writes it
(`src/results.rs`), and now cleans up right there (`end_left` in `src/jobs.rs`). pueue holds its lock and waits for that. So
nobody sees the result before the rest is gone, and no job starts.

**What**: every job of this daemon has a record of its process group. The record whose first process has ended is the
finished job's. A record whose first process lives, or where the system does not tell, is left alone: that is a job beside
it. If the first process has ended, its group is ended and the record is removed.

**How it fits with [which processes belong to a job](2026-12-24-which-processes-belong-to-a-job.md)**: it is the same function
that ends a job after a crash (`end` in `src/jobs.rs`), with the same rules (`whose`, `kill_group`, and `tree::end_rest` for
what the processes of the group have started). A finished job is found by its process group, and only by that. As its
first process is gone, two things follow by themselves:

- What a live process of the group has started is ended too, for example the command below a `timeout` whose shell is
  still there.
- What has a group of its own, and was started by the first process itself, goes on: `set -m; CMD &`. Its parent has ended.

**What cannot be ended** in 3 seconds: a line in the daemon's log, the record is removed, and the job counts as over. Unlike
after a crash, nothing is left stopped for another try. The whole daemon waits in these 3 seconds, also `status` and the
other groups.

**If the daemon dies meanwhile**: before the first signal, it notes the result of the job, in the way in which it notes results
that cannot be saved ([decision](2026-12-24-results-the-queue-file-lacks.md)). The next daemon ends the rest. If it finds the
note, the job keeps its own result, and what cannot be ended holds up nothing. Without the note nobody knows whether the job
had ended, and it is treated like one that was running.

**A record stays** if pueue has logged an error and the queue file is older than the start of the job. The queue may not
have been saved then, and without the record the next daemon would run the job a second time.

**Records of jobs that had ended** when the next daemon starts come from an older qrun, which kept them. What is left of
these jobs is ended as well, by the same rules. What cannot be ended gets a line in the log and holds up nothing.

**Two versions at once**:

- Older daemon, newer command: nothing is ended when a job finishes, as before, until the new daemon takes over. That one
  then ends what is left of the jobs, also of those that had finished under the older one.
- Newer daemon, older command: the daemon does all of it, so it works. `cancel` of the older qrun looks only for the records
  of running jobs, and those are there.
- Jobs that an older qrun has queued get their record when they start, so they are cleaned up like all others.
- An older daemon after a newer one: it finds only records of jobs that were running, in the form that it knows.

**How to detach something on Linux** is `setsid -w sh -c 'CMD &'`, not `setsid CMD &`. With the latter the job can end before
`setsid` has made the new session, and then `CMD` is still a part of the job and is killed. In the former, the job goes on until
the session is there. `-w` is for the case that `setsid` is itself the first process of the job; it then works in a child, and
would not wait for it otherwise. On macOS, a shell with `set -m` makes the group itself before it goes on.

## Why

- The promise about the next job is priority 1 in [goals](../goals.md), correctness. Where pueue waits for the
  cleanup, there is no gap, and nothing that a new job could wait for in vain.
- One way to end a job. A second one would have its own mistakes about numbers that were given out again.
- The first process of a running job is a child of the daemon. That tells the jobs beside it apart without a list of
  one's own.

## Alternatives considered

- **A thread of the daemon, and a new job that waits until no older record has its place** (named in the ticket). Two
  parts that must agree across versions, and a record that stays for whatever reason holds up a place for ever.
- **pueue's callback.** It runs beside the start of the next job.
- **Not to touch what is left of jobs that finished under an older daemon.** It would run on beside the next job, which is the
  fault that this repairs.
- **A pause for processes that are about to detach themselves.** Any length is wrong on a machine under load.
- **To treat a process group with a process of another user in it as the job's on macOS.** macOS does not tell when such a
  process started, so by the rules after a crash the group cannot be confirmed. Filed:
  `2026-12-25-group-with-a-process-of-another-user.md`.

## Consequences

- It depends on one more use of a line of pueue's log. The version of pueue is pinned, and tests fail if the
  line changes.
- `jobs/` in the daemon's directory now holds only the records of jobs that run, but for those that stay after an error.
- Between the moment when pueue has read the exit code and the look at the group there are some microseconds. The number
  could be given out again in them only if nothing is left of the group. Then `whose` sees another process that started
  later, or one that does not come from this daemon.
- On macOS, if one process of the group runs as another user, nothing of the group is ended, and the log says so.
- If the record cannot be read when the job ends, what is left goes on, and the log says so.
- Updated: [daemon](../features/daemon.md), [architecture](../architecture.md), README.
