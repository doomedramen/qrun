# Every job records its process group, and the next daemon ends the jobs of a dead one

| Field | Value |
|---|---|
| Date | 2026-12-24 |
| Made by | agent |
| Ticket | 2026-12-24-daemon-crash-overlap.md |
| Status | accepted; "What a job that had ended left behind" is overturned by 2026-12-24-review-pack-recommendations.md, and the last sentence on Linux under "Consequences" by 2026-12-24-systemd-unit-leaves-processes-alone.md; "A job that leaves its process group is not ended" under "Consequences" is overturned by 2026-12-24-which-processes-belong-to-a-job.md (what a process of the job has started is ended too, unless it has a session of its own); that a job is reported as killed if the daemon dies between its end and saving that, by 2026-12-25-a-finished-job-is-cleaned-up-as-pueue-notes-its-end.md (it keeps a result that was noted); and that on macOS a process of another user cannot be read, by 2026-12-26-a-process-of-another-user-can-be-the-jobs-on-macos.md (the rest of such a job is ended); on Linux the names of the directories in `jobs/`, by 2026-12-29-a-boot-is-also-known-by-its-pid-namespace.md |

## Decision

**The record.** pueue starts a job with `sh -c COMMAND`. Through its `shell_command` setting
qrun puts a few lines of shell before that. They write a file named after the shell's process
id, which is also the id of the job's process group, and then `exec sh -c COMMAND` in the same
process. The file holds the job's place in its group (`PUEUE_GROUP`, `PUEUE_WORKER_ID`), and on
Linux the start time of the process. If the file is not there after it was written, the job
does not run and ends with exit 125.

**The files** are in `jobs/BOOT.FAMILY.PID/` in the daemon's directory, one such directory for
each daemon. `BOOT` changes with each start of the machine. `FAMILY` is something all processes
that come from the daemon share: on macOS the coalition, which launchd makes for each of its
jobs, on Linux the session. The coalition belongs to the launchd label and stays the same when
the daemon is started again, so it says that a process comes from this queue's daemon, not from
which one. Either is `unknown` if the system does not tell.

**The next daemon**, once it has the lifetime lock and before pueue starts:

1. renames the old directory, so that a job that is just starting no longer finds its file, and
   does not run;
2. reads the queue file that the dead daemon left, and picks the records of the jobs it calls
   running, and any record that is newer than that file. Without a queue file that can be read,
   it picks all;
3. ends each of these process groups with SIGKILL, as `cancel` does, and waits until no live
   process is in it. After 3 seconds it gives up: one line, and no job starts. The next command
   tries again;
4. if a record was newer than the queue file and its job was not called running there, notes
   that job in the file as killed. pueue saves the queue right after each start, so there is at
   most one, and it is the job that pueue takes first from that group.

**Whose process it is.** A process group is ended only if the machine has not been restarted,
all its processes are of the daemon's family, and its first process, if it still lives, started
no later than the record was written.

**When something cannot be read**, no signal is sent and no job starts: a live process of the
group that the system does not let us read (one that runs as another user, for example), a group
that holds the job's processes and others, a list that cannot be made, a record that cannot be
opened, a boot or family that is not known. After the 3 seconds there is one line that names the
process group. It goes on by itself once that group is gone.

**Numbers that are never used**: 1 and below, and the daemon's own group. `kill` takes -1 for
every process of the user. They are refused when a record is read and again right before the one
call that sends the signal.

**What a job that had ended left behind** is not touched, and nobody waits for it.

## Why

Priority 1 in [goals](../goals.md), correctness: no overlap. The rest follows
[After a crash](../features/daemon.md): the running job is ended and reported as killed.

- The record is written by the job itself, so there is no moment in which a job runs without
  one, whatever ends the daemon. A panic removes `pueue.pid`; nothing here needs that file.
- A process id and a start time do not cover a job whose first process has ended while its
  children live. The family does. The kernel gives out no process id that is still the id of a
  group, so the number cannot change hands while such children live.
- On macOS all launchd jobs are in session 1, so the session would not tell a job from any
  other program there.
- The lines before the job are shell, not qrun, because the `qrun` binary can be replaced or
  gone while its daemon runs. They set no variable and leave no process or open file behind.

## Alternatives considered

- **A lock that every job inherits.** It shows that something still lives, but not what, so
  nothing could be ended. A process left behind by a job that ended well holds it too, and the
  next daemon would wait for it, perhaps for ever. The job would see one more open file.
- **`ps` for the start time, in the job's shell**: a second program before each job, found
  through the job's own `PATH`.
- **Take the environment of a process as proof**: macOS hides it for the system's own programs,
  and a program can clear it.
- **End everything that is recorded**: would also end what a finished job left behind, which
  today lives on when the daemon is stopped or not.

## Consequences

- A daemon can die between starting a job and saving that. The queue file still calls the job
  queued then, and without step 4 it would run twice, which must never happen
  ([goals](../goals.md)). It was seen: 3 of 40 jobs, with the daemon killed 40 times. qrun
  writes pueue's queue file for this, once, while no daemon runs.
- If it dies in the moment (up to 0.3 s) between the end of a job and saving that, the job is
  reported as killed, as before, and what it left behind is ended.
- The number of the macOS call for the coalition is in the kernel's published sources, not in
  the SDK. If it stops working, the job of a dead daemon is not ended any more: no job starts
  until it has ended by itself or was ended by hand.
- The same holds for a job that runs a program as another user (`sudo`). `cancel` cannot end
  such a program either.
- If somebody deletes `jobs/` under a live daemon, no further job runs: each ends with exit 125
  and says to stop the daemon once no job runs, after which the next command starts a new one.
  The jobs that run at that moment go on as usual. But their records are gone: if the daemon is
  then killed too, they are not ended, and the next job overlaps with them (tried on 2026-12-24).
- With `SHELLOPTS=xtrace` exported by the caller, the lines before the job are traced into its
  output. Turning that off for them would change the variable that the job inherits.
- With `qrun daemon` started by hand in a terminal, the family is that of the terminal. There,
  too, the start time is what is left.
- A job that leaves its process group is not ended; `cancel` does not end it either.
- The daemon removes records of jobs that are gone once an hour.
- Linux: built for the same rules, and checked in milestone 2. Under systemd the unit ends its
  processes itself when the daemon dies.
- Updated: [daemon](../features/daemon.md), [architecture](../architecture.md).
