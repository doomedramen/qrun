# After a crash a setuid program is ended if the user may end it, and an unreadable queue file keeps its time in its name

| Field | Value |
|---|---|
| Date | 2026-12-24 |
| Made by | agent |
| Ticket | 2026-12-24-unreadable-queue-file.md |
| Status | to review; point 2 is overturned for macOS by 2026-12-26-a-process-of-another-user-can-be-the-jobs-on-macos.md |

## Decision

1. **Setuid programs on macOS.** The call by which qrun reads when a process started (`proc_pidinfo`)
   refuses a program that runs with the rights of another user, such as `top`. If qrun may send the process a
   signal, it reads the start time with `sysctl` instead (`KERN_PROC_PID`), which shows it for every process.
   The rule for ending a process group stays as [decided](2026-12-24-end-jobs-of-a-dead-daemon.md): all its
   processes are of the daemon's family, and its first one started no later than the record.
2. **A process that qrun may not signal** (`sudo`) still counts as one that cannot be read: no signal is
   sent, no job starts, and the line says what the user can do.
3. **The kept queue file** is `state.json.unreadable-` and the time in UTC, to the microsecond. qrun never
   deletes it. If it cannot be renamed, the daemon does not start.
4. **How the command learns of it.** The daemon writes a line that begins with `qrun note: ` to
   `daemon.log`, and the command that started it prints that line, also if the daemon fails after that.
5. **A job that is known to be killed** is noted as killed in the queue file before pueue starts.

## Why

- 1: priority 1 in [goals](../goals.md), correctness, asks for the same proof as for any other job, and here
  it is the same. `cancel` ends such a program too. Tried with `top`: real user id that of the user,
  effective user id 0, `proc_pidinfo` refused, `kill` allowed, and the start time there.
- 3: a fixed name would replace a file that was kept before.
- 4: a line that begins with `qrun: ` is the reason why a daemon has ended, also to an older qrun, and on
  macOS an older qrun can start a newer daemon. It ignores the new line.
- 5: pueue takes what the file calls running for killed, but only once it runs. When the start fails before
  that, the next daemon no longer sees that there was a crash.

## Alternatives considered

- **Count a process that may be signalled as the job's, without its start time**: enough for the others in
  the group, not for the first one, whose number can have been given out again.
- **End the part of a `sudo` job that qrun may end**: the rest would go on without the job's shell and still
  hold up the queue.
- **Put the reason why the file cannot be read into the line**: the parser's message can quote the file,
  which holds the environment of every job.

## Consequences

- The kept files stay until the user deletes them. Like the queue, they hold the environment of the jobs,
  and like it they are in a directory of mode 0700.
- Linux needs nothing for 1, because `/proc` shows the start time of every process.
- Updated: [daemon](../features/daemon.md), [architecture](../architecture.md).
