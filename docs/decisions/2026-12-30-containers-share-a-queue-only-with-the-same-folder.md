# Containers share a queue only for a folder that both have, and a job of another one holds the next job until it is gone

| Field | Value |
|---|---|
| Date | 2026-12-30 |
| Made by | agent |
| Ticket | 2026-12-29-containers-that-share-a-queue-overlap.md |
| Status | to review |

## Decision

On Linux a command can use the queue of a daemon in another container, sandbox or PID namespace. macOS has none of these, and nothing changes there.

1. **Files.** `run` and `submit` queue nothing, and attach to nothing, if the folder of the job is another one where the daemon runs: one line, exit 125. If the folder is
   the same, but the system around it is not (none of `/`, `/usr` and `/nix/store` is the same), the job is queued, and one line says that it sees the programs there. If
   both are the same, as in a sandbox that shows the files of the host, nothing is said. For the folder `/` itself, which every sandbox makes anew, the system decides.
   - The daemon keeps its `/proc/self/mountinfo` in `jobs/DIR/mounts`, up to date. The command looks up the folder there and in its own: file system and path in it. If
     one of them cannot tell, all is as before.
2. **`cancel`.** Where the numbers in the records do not count for the command, it asks the daemon to end what `timeout` and the like have put into groups of their own, by a file
   `jobs/DIR/cancel.PGID` and a byte into the pipe `jobs/DIR/cancel`. The daemon does that as `cancel` does it, and removes the file.
3. **After a crash.** The daemon holds a shared lock on `jobs/DIR/alive`, on a descriptor that all jobs inherit. The next daemon tries the lock if the numbers do not count for it.
   While something holds it, no job starts: one line, exit 125, which says to run `qrun status` where the dead daemon ran, or to end that container. If it is free, the
   jobs are gone. A container that was started again or replaced finds it free. No such line says `kill`.

This overturns one sentence of the [daemon doc](../features/daemon.md): of a folder that exists at the same path outside of a service with files of its own, it said that the job runs in
that one. Such a job is refused now as well.

## Why

- A wrong result with exit 0 and overlapping jobs are what must never happen ([goals](../goals.md)). A refused command costs a turn.
- The lock tells the two cases apart that nothing else tells apart from inside a container: the other one still runs, or it was replaced.
- The rule looks at files and not at PID namespaces, because agents run in sandboxes with a PID namespace of their own beside a daemon outside. Their jobs run in the right place, and go on
  doing so without a word.
- Containers of one project, with the project mounted in both, share a queue today and get the right folder. To refuse them would take that away.

## What the lock cannot do

- A program that closes descriptors it does not know loses the lock (`sudo`, `ssh`, a child of Python's `subprocess`). The shell that started it mostly keeps it: `dash`, the `sh` of
  Debian and Ubuntu, stayed in both trials. If all of a job have closed it, its daemon has crashed, and the next command comes from another PID namespace, the next job starts beside it.
- What a job has detached (`setsid`) keeps the lock. It holds up the queue only if a job was running at the crash and the next command comes from another PID namespace. `qrun status`
  where the daemon ran gets the queue going, as the line says.
- A file system without locks: the daemon does not start there, because it needs one for `daemon.lock`. If only this lock fails, `alive` is removed, and all is as with an older qrun.

## Alternatives considered

- **Refuse every daemon of another PID namespace.** The simplest rule. It would lock out all agents in a sandbox with `--unshare-pid`, and it does not tell a container that
  runs from one that was replaced, so after a crash it needs the lock as well.
- **Refuse other containers also for the same folder.** Safer: a test run could use another compiler than its caller thinks. But it works today, so there is a line instead.
- **Compare the folder by device and inode.** Only the daemon could do that, for each job, after the command has attached to a job or queued it.
- **`cancel` only says that something may go on.** Every `cancel` in a sandbox would say so, and the jobs would still overlap.
- **A lock for each record.** The shell that writes it cannot lock, and `flock` is not everywhere.
- **`getsid(N)`** to tell a hidden process group from the job: it counts in one PID namespace only.

## Consequences

- Not covered: `cancel` where the daemon itself sees the `/proc` of another PID namespace (started under `unshare --pid` without `--mount-proc`). It cannot find its own jobs, so what `timeout`
  runs goes on. After its crash the lock holds the next job.
- Daemons of an older qrun have none of the three files. Until such a one has ended, all is as before. An older command does not look at the files.
- Every job on Linux has one more open descriptor, 100 or the next free one, only to read. LVM's programs name such a descriptor on stderr.
- Containers without a common folder cannot share a queue. With a `QRUN_HOME` for each, their jobs can overlap.
- Updated: [daemon](../features/daemon.md) ("Containers and sandboxes that share a queue", "How it is launched", "Where `/proc` hides processes"), [run](../features/run.md),
  [cancel](../features/cancel.md), [architecture](../architecture.md), [installing](../installing.md).
