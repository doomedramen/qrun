# Jobs that were late get the time that is left, also after a crash

| Field | Value |
|---|---|
| Date | 2026-12-26 |
| Made by | agent |
| Ticket | 2026-12-26-each-job-gets-its-share-of-the-time.md |
| Status | to review |

## Decision

1. **One way for all jobs that are ended together**, when jobs finish and after a crash (`end_all` in `src/jobs.rs`): each gets
   its share of the 3 seconds. Then those that were late share what is left, until none is late or the time is up.
2. **After a crash all jobs are gone through before one is reported.** If one of them cannot be ended, no job starts, as
   before, and the line names the first such job. The others are ended by then.
3. **A process that is still ending when the share of its job is over counts as late**, not as gone. It counts as gone only
   when all of the time is up.
4. **The 3 seconds are not made longer.** Where the queue cannot be saved they still count again for each of the jobs that
   ended together.

## Why

- 1 and 2: [daemon](../features/daemon.md) said that each job gets its share. After a crash those behind one that could not be
  ended got none, and ran on for as long as it was there. And a job that needed longer than its share was reported although time
  was left.
- 3: the next job could meet the port or the lock of such a process
  ([decision](2026-12-26-a-process-that-is-ending-is-waited-for.md)). Correctness is priority 1 in [goals](../goals.md).
- 4: the daemon ends right after that. To remember across calls what was given up would be more code for a case in which nobody
  gains time.

## Alternatives considered

- **No second try after a crash, because the next command tries again** (point 4 of
  [the record on processes of another user](2026-12-26-a-process-of-another-user-can-be-the-jobs-on-macos.md)). That command fails
  with exit 2 although the time was there.
- **To look at all jobs in turn, a step at a time.** No shares would be needed, but `tree::end_rest` stops a whole job and ends
  it from the outside in, and would have to be taken apart for that.

## Consequences

- Every try goes by the same rules as the first one: each process is confirmed again before it gets a signal.
- After a crash the first command can wait up to 3 seconds where it gave up sooner before.
- If a daemon ended by itself without stopping its jobs, and one of these cannot be ended, the result of the others is unknown
  (exit 125) once the queue goes on: they were ended in a try that failed, and nothing notes that. It was so before for those
  that came before the one in the way. After a crash (`kill -9`) they are reported as killed, as always.
- Two versions at once: nothing that is saved changes. Under the daemon of an older qrun it is as before.
- Updated: [daemon](../features/daemon.md).
