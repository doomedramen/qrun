# On macOS the list of processes is made from calls that wait for no process

| Field | Value |
|---|---|
| Date | 2026-12-29 |
| Made by | agent |
| Ticket | 2026-12-29-a-slow-start-of-any-program-silences-the-daemon.md |
| Status | to review |

## Decision

1. **The list**: the numbers come from `proc_listpids`, and what is needed of each process from `proc_pidinfo`: its parent, its process group
   and its state with `PROC_PIDT_SHORTBSDINFO`, asked in a way that also finds zombies and what is ending. The same goes for the look at one
   process and at one group. `sysctl` with `KERN_PROC_ALL` and `KERN_PROC_PGRP` is no longer used.
2. **What tells a process from others with the same number** is the number that the system gives each process for life
   (`PROC_PIDUNIQIDENTIFIERINFO`), no longer the time of its start. It is read before and after the rest, so that all of it is about one process.
3. **`sysctl` is asked about one process only** (`KERN_PROC_PID`), and only for the start of a process of another user in the job's own group,
   or if the system refuses the calls of point 1 for a process. It gets one second. Without an answer the start is not known, and nothing is
   signalled on such grounds, as before.
4. **A list that was cut short is made again.** `proc_listpids` has room for 20 processes more than there were a moment before it goes
   through them, and leaves out the rest without a word: the oldest first among the living ones, and before them the zombies. So a list counts only if launchd, the
   oldest of all, is in it. A zombie that leads a group is asked for by the number of the group if it is missing.
5. **Before the log says that the next job runs beside something**, qrun looks again, for up to half a second: the last signal may have been
   sent just as the 3 seconds were over.
6. **A signal is waited for only for a moment** (0.1 seconds). macOS comes back from `kill` for a process that is in the middle of its start only once
   that is over. The call goes on in a thread, and the process gets the signal before it does anything. What has to be true for a signal is looked at in
   that thread, right before it.

## Why

- `sysctl` waits for each process that is in the middle of its start (`posix_spawn`), whoever owns it, and the daemon holds pueue's lock meanwhile. Shown with a
  program whose start the system holds up because it opens a FIFO for it that nobody writes to: all lists of this kind on the machine waited until it was opened.
  A watcher saw the same with programs that launchd started, for up to 0.6 seconds. In both, every call of point 1, `getsid`, the coalition and
  `kill` with signal 0 answered at once for that very process.
- The start of a process of another user is told by `sysctl` only, and the list has all users' processes in it. The unique number is told of all of them.
  It stays the same through `exec`, `posix_spawn` in place, a setuid program and as a zombie (tried on macOS 27.2).
- Compared with the old list between two old ones: the ticket has the figures. No process was missing, and parent, group and state differed only for
  one that was stopped and let go on all the time.
- Point 6: a job can be the one that is slow to start a program, and a test that was just built is what qrun's users run. Tried: SIGSTOP and
  SIGKILL to such a process, or to its group, came back when its start was over, and to the one that starts it at once. SIGKILL to that one ended the start
  too. Without a limit `cancel` took as long as the start, 7 seconds in the trial, and now 3.8.
- Point 4: read in the kernel's published sources, not seen.

## Alternatives considered

- **`sysctl` in a thread, with a time limit.** Without its answer there is no list at all, so what a job has left would run on beside the next one.
- **`PROC_PIDTBSDINFO`, which has the start.** The system refuses it for processes of other users, `sudo` in a job among them.
- **Only the processes below the job, by `proc_listpids` for a parent and for a group.** Less to ask, but another way to find what belongs to a job, for no
  gain that anyone would notice: the whole list takes some 10 ms.

## Consequences

- The list takes about twice as long as before (9 instead of 4 ms for 800 processes, on a busy machine).
- The daemon waits up to half a second longer for what it cannot end, 3.5 seconds in all, before other commands get an answer.
- Linux is as before, but for point 5: there too the line could be wrong.
- For a job that is slow to start a program itself, the 3 seconds are used up, and then what starts the program is killed. If the system goes on with
  the start even then, the process stays until that is over, and gets its SIGKILL then. pueue, which sends the last signal to the group of a
  cancelled job, would wait for it.
- Where a sandbox forbids `proc_pidinfo`, the list needs a thread for each process and is slower. Where it forbids `proc_listpids`, there is none; `cancel` needed that call before too.
- Changes how [a process of another user](2026-12-26-a-process-of-another-user-can-be-the-jobs-on-macos.md) is read, not what follows from it.
- Updated: [daemon](../features/daemon.md).
