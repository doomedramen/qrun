# On macOS, a process of another user is known as the job's by its family and its start, like any other

| Field | Value |
|---|---|
| Date | 2026-12-26 |
| Made by | agent |
| Ticket | 2026-12-25-group-with-a-process-of-another-user.md |
| Status | to review; that there is no second try after a crash (point 4) is overturned by 2026-12-26-late-jobs-get-the-time-that-is-left.md |

## Decision

1. **It can be confirmed, by the same two things as every other process of a job**: its family (the coalition,
   `proc_pidinfo` with `PROC_PIDCOALITIONINFO`) and its start (`sysctl` with `KERN_PROC_PID`). The rule for the process group
   stays as [decided](2026-12-24-end-jobs-of-a-dead-daemon.md): all its processes are of the daemon's family, the start of
   each can be read, and its first one started no later than the record.
2. **So the rest of the job is ended**, when it finishes and after a crash, although one process of the group runs as another
   user (`sudo CMD &`). That one stays: the system refuses the signal. What it means is as before: after 3 seconds one line in
   the log if the job had finished; one line, exit 2, and no job starts if it was running when the daemon died.
3. **What cannot be read still gets no signal**, and nothing in its group does: no family, no start, or another family.
4. **The 3 seconds are for all jobs that end together.** Each gets its share of the time that is left. What could not be ended
   in its share is tried once more, in the time that the others did not need. After a crash each job that was running gets its
   share too, but no second try: no job starts then, and the next command tries again.
5. **A process group counts as empty only if a second list shows nothing new**, when a process that was in the first one has
   ended by the time it is looked at.
6. **What was stopped of the job's own group is ended also if something else ends the first process meanwhile.**

## Why

- 1: seen on macOS 27.2. Of the 199 processes that ran as another user at that moment, `proc_pidinfo` refused the start of
  every one, and told the family of every one; `sysctl` told the start of every one. For a process of one's own both calls tell
  the same start. The kernel's published sources say why (read, not tried): only some of the questions to `proc_pidinfo` check
  the user, and a program that is started, setuid or not, keeps its coalition and its start.
- No real `sudo` was tried on the Mac. The system's setuid programs do not stand in for it all the way: qrun may signal them,
  because their real user is still the caller. So the two halves were shown apart: launchd (process 1) for what can be
  read, and a process that acts in the tests as if it refused the signal.
- That we may not signal a process says nothing about whose it is. It was asked for in
  [the decision on setuid programs](2026-12-24-setuid-programs-and-the-kept-queue-file.md) before the start was read, and gave no
  proof that is missing now.
- No process gets a signal on weaker grounds than before: each one was confirmed by its own family and start, and the system
  itself refuses the signal to those of another user.
- 2: priority 1 in [goals](../goals.md), correctness: the job's other processes ran on beside the next job. Linux does the
  same already.
- 4: three such jobs held up the daemon for 9 seconds. pueue has read the exit codes of all jobs that ended together before
  it tells of the first one, so qrun can end what is left of all of them at once.
- 5: a process can start another one after the list was made, and end before it is looked at. Seen by reading only. The
  second list is made when all of the first are gone, so what they have started is in it.

## Alternatives considered

- **To leave the group alone, as before.** The safe side only if the process cannot be confirmed, and it can.
- **To leave it alone after a crash only**, because the rest "would go on without the job's shell and still hold up the
  queue" (the setuid record). It holds up the queue either way. With the shell alive the job would go on with its next
  line once the user has ended the `sudo`.
- **To give up at once on what refuses the signal.** Such a program often ends by itself when the job around it is gone.
- **3 seconds for each job, and the doc says so.** Simpler, but the daemon answers nobody meanwhile.
- **Only shares, without the second try.** One of many that is merely slow would be given up after a fraction of a second, and the
  next job would run beside it.

## Consequences

- After a crash the line for such a job is now `cannot end process group N`, not `cannot tell whether`.
- `cancel` now finds a job whose first process itself runs as another user (`exec sudo CMD`), as on Linux, and ends the rest of it.
- A job that ends while the daemon is busy with others has its own 3 seconds, after the daemon has answered the commands
  that wait.
- If the queue cannot be saved at that moment, the records stay and are gone through again for each of the jobs that ended
  together. The daemon ends right after that anyway.
- After a crash the start of the daemon can take 3 seconds for the jobs that were running, and 3 more for what finished
  ones have left. The latter is as before.
- Two versions at once: nothing that is saved changes. Under the daemon of an older qrun it is as before.
- Overturns point 2 of [the setuid record](2026-12-24-setuid-programs-and-the-kept-queue-file.md) for macOS, and what
  [the record on a finished job](2026-12-25-a-finished-job-is-cleaned-up-as-pueue-notes-its-end.md) says of a group with a
  process of another user.
- Updated: [daemon](../features/daemon.md).
