# The daemon notes the results that it cannot save, and a result that nobody noted is unknown

| Field | Value |
|---|---|
| Date | 2026-12-24 |
| Made by | agent |
| Ticket | 2026-12-24-queue-file-cannot-be-saved.md |
| Status | to review; point 5 is overturned by 2026-12-25-cancel-has-the-queue-saved-first.md, point 3 (the job is stashed for 10 seconds only), and by 2026-12-25-not-queued-only-when-certain.md (it counts as queued only if that is saved, and the command can also end with `the job may have run, or may run later`) |

## Decision

pueue ends its daemon when it cannot save the queue after a job has started or ended. The queue file goes on
calling the finished job running, and the next daemon would take it for killed.

1. **Where the result comes from.** pueue logs `Task 3 finished with result: Failed(7)` before it saves. qrun
   sets up the daemon's log itself and reads that line in the same thread.
2. **The note.** When pueue logs an error, the results that are newer than the queue file are noted in
   the daemon's directory in `jobs/`, each as an empty file `result.TASK.EXIT.TIME`. The daemon keeps a
   file of 64 KB there and deletes it first.
3. **The next daemon** puts the noted results into the queue file before pueue starts.
4. **Without a note**, a job that the file calls running counts as killed if its first process still lived
   and is ended now, or if the daemon was killed (its `pueue.pid` is still there). Otherwise the daemon
   ended by itself and its result is unknown: `result unknown`, exit 125.
5. **A refused job.** pueue takes a job into its queue before it saves that. qrun stashes such a job, which
   keeps it from starting, and then removes it. If it has started by then, it is queued like any other.

## Why

- Priority 1 in [goals](../goals.md), correctness. The ticket allows the job's own code or "not known".
- 1: nothing else in pueue tells the result before it saves. The version is pinned to an exact one. If the
  words change, a test fails, and a result is unknown and not wrong.
- 2: on a full image (24 MB, APFS and HFS+) not even an empty file could be created, and on APFS nothing
  could be renamed. After a file of 64 KB had been deleted, files could be created at once.
- 4: after a crash everything stays as [decided](2026-12-24-end-jobs-of-a-dead-daemon.md).
- 5: a removal alone could come after the start and even the end of the job, and would delete its result.

## Alternatives considered

- **The shell that starts a job stays and writes the exit code**, as the ticket suggests. It would also
  help after a crash. But the job is then no longer the first process of its group, a shell cannot tell
  `exit 137` from a signal, and it needs the reserve as well.
- **Ask the system for the exit code beside pueue** (`waitid` with `WNOWAIT`): it has to be faster than
  pueue, which looks every 300 ms, so sometimes it would miss one.
- **pueue's `callback`**: a process for every job, which may still run when the next daemon starts.
- **Hold the daemon until it can save**: commands would get no answer and no reason, and SIGTERM would not
  end it.
- **Unknown also after a crash**, if the job's first process is gone: as good a reason, but it changes what
  "After a crash" in [daemon](../features/daemon.md) says, and this ticket does not need it.

## Consequences

- Overturns the word `error` in
  [the report of a job that never started](2026-12-24-report-of-a-job-that-never-started.md), point 4. It had
  never been seen, and it does not say that the result is not known. The exit code stays 125.
- The daemon's log no longer obeys `RUST_LOG`. A failed write to it is ignored; before, it could end the
  daemon with a panic.
- An older qrun that starts the next daemon ignores the notes and reports killed, as it always did.
- If something fills the 64 KB before the notes are written, the results are unknown.
- Updated: [daemon](../features/daemon.md), [log](../features/log.md), [run](../features/run.md),
  [architecture](../architecture.md).
