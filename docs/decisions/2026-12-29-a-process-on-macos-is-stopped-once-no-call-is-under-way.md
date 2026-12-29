# On macOS a process counts as stopped only once no call to the system is under way in it

| Field | Value |
|---|---|
| Date | 2026-12-29 |
| Made by | agent |
| Ticket | 2026-12-29-two-processes-of-a-cancelled-job-were-left-on-macos.md |
| Status | to review |

## Decision

When a job is ended, all of it is stopped first, and the look at the processes is repeated until it shows nothing new (`stop` in `src/tree.rs`).
Two things were missing on macOS:

1. **A process that the system shows as stopped counts as running** as long as one of its threads runs or waits in a way that a signal does not
   interrupt (`proc_pidinfo` with `PROC_PIDLISTTHREADS` and `PROC_PIDTHREADINFO`).
2. **Before the look counts as the last one, each process group that a process of the job leads is listed once more**, and all that is in it has to be
   known already. If not, the group gets SIGSTOP again and everything is looked at again. A group in another session is left alone.

## Why

- Priority 1 in [goals](../goals.md): jobs do not overlap.
- Point 1: macOS shows a process as stopped at once, also in the middle of `fork`, and the new process then comes unstopped. Tried on macOS 27.2: of 600 processes
  that forked all the time and were stopped, 287 got another child after they were shown as stopped. With point 1 it was 0 of 2000.
- Point 2: the list has numbers, and each process is looked at after that. One that has started the next and ended in between was left out without a word, so the
  look showed nothing new while the group went on.
- Why nothing gets through, for a group in which each process starts the next one and ends: at the last look, all that was known had come to a halt or ended before
  the group was listed. The system makes that list at one moment, in which no process starts or ends, and a new process is in the group before `fork` comes back to its
  parent. So if one still ran at that moment, it is in the list. It is not among those that had come to a halt, so it is unknown, and the look was not the last.

## Alternatives considered

- **To look a second time after a pause.** It makes the case rarer and proves nothing.
- **To kill at once instead of stopping first.** SIGKILL does not take back a `fork` that is under way either, and once a parent is gone, what it has started in a group of its own is
  not found any more.
- **To do the same for the job's own process group.** Not needed: `end` in `src/jobs.rs` lists that one again until it is empty, before the next job starts.

## Consequences

- The end of a job waits until each of its threads has had its turn once more, which can take some milliseconds on a busy machine. A job that ends and leaves nothing is not looked at.
- The limits stay: after 3 seconds what was found is ended, whether or not the last look was reached. A thread that hangs in the system uses up this time.
- If the system does not tell of the threads, as for a process of another user, a stopped process counts as stopped, as before.
- Linux is as before. There a process is shown as stopped only when it has come to a halt, and a signal to a group also reaches what is being started in it.
- Updated: [daemon](../features/daemon.md).
