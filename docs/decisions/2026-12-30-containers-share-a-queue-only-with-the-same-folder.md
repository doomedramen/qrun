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
   - The command asks the daemon which device and inode it finds at the path, and at `/`, `/usr` and `/nix/store`, and compares them with its own: a file `jobs/DIR/folder.ID` with the
     path, a byte into the pipe `jobs/DIR/folder`, and the answer in `answer.folder.ID`. So it counts what the daemon has there now, also if the folder was replaced on the host. Without an
     answer within 5 seconds nothing is queued. A command in the mount namespace of the daemon (`jobs/DIR/place`), and so every one on a plain machine, does not ask.
2. **The next daemon.** So every queued job has the folder it was queued from, as long as that daemon lives. The next one can run elsewhere. When it takes over, a queued job whose folder is
   another one there does not run: `cannot start in /work: ...`, exit 125. For that a job brings along what its folder is known by, in the variable `QRUN_FOLDER`. It is the same folder if
   one of these holds:
   - **The same container**: the layer into which it writes (`upperdir` of its `/`). It is the same after a restart, so a container that was started again runs all of its queued jobs.
   - **The same place**: the disk or volume, and the path in it. So a folder that was deleted and made anew at its place is the same one, as before.
   - **The same inode, with the time when the folder was made**, but only where no copy can have both. A snapshot has them too (see the table).

   In doubt it is another one: a wrong result with exit 0 is worse than a job that is given up with a reason. Only a machine that was started again and shows no container keeps its jobs in doubt.
   Without a readable `/proc/self/mountinfo` nothing is compared. Device and inode alone do not do here: a container that is started again can get another device number for its own `/`, and a new
   container gets the numbers of one that has ended (in a trial even that of the mount namespace).
3. **`cancel`.** Where the numbers in the records do not count for the command, it asks the daemon in the same way (`jobs/DIR/cancel.PGID`, pipe `jobs/DIR/cancel`) to end what `timeout`
   and the like have put into groups of their own. The daemon does that as `cancel` does it.
4. **After a crash.** The daemon locks the output file of each job as it starts (`flock`, shared), by the descriptor that pueue gives the job as stdout and stderr. So every process of the
   job that still has one of the two holds the lock. An empty file `jobs/DIR/locks` says that the daemon does this. The next daemon tries the locks if the numbers do not
   count for it. While something holds one, no job starts: one line, exit 125, which says to run `qrun status` where the dead daemon ran, or to end that container. If all are free, the
   jobs are gone. A container that was started again or replaced finds them free. No such line says `kill`.

This overturns one sentence of the [daemon doc](../features/daemon.md): of a folder that exists at the same path outside of a service with files of its own, it said that the job runs in
that one. Such a job is refused now as well. The price: a job that does not need its folder, such as `run -- echo` from the private `/tmp` of a sandbox, is refused too.

## When the inode proves that a folder is the same

"Same place" and "same container" are already ruled out here. A plain machine is one where neither side has an `overlay` as its `/`.

| File system | What differs | Same boot | After the next start of the machine |
|---|---|---|---|
| btrfs, bcachefs | the path in it: a snapshot, or renamed | another folder | another folder |
| ext4, xfs, f2fs, tmpfs: no snapshots | the path in it: renamed | the same | the same (tmpfs: below) |
| any on a disk | the disk (`/dev/...`), not the path: renamed by the system, or an LVM snapshot or another copy | another folder | containers: another folder; plain machine: the same |
| zfs | the source: a clone | another folder | another folder |
| virtiofs, network and others | the path or the source | another folder | another folder |
| tmpfs, and `fuse-overlayfs` as `/` | the mount | another folder | containers: another folder; plain machine: the same, since nothing is left of it but the path |

So the start of the machine is always recorded, also for a disk. Each row has at least one line in a unit test in `src/place.rs`.

## Why

- A wrong result with exit 0 and overlapping jobs are what must never happen ([goals](../goals.md)). A refused command costs a turn.
- The lock tells the two cases apart that nothing else tells apart from inside a container: the other one still runs, or it was replaced.
- The rule looks at files and not at PID namespaces, because agents run in sandboxes with a PID namespace of their own beside a daemon outside. Their jobs run in the right place, and go on
  doing so without a word.
- Containers of one project, with the project mounted in both, share a queue today and get the right folder. To refuse them would take that away.

## What the lock cannot do

- A job of which no process has the stdout or stderr that it was given is not seen: `exec PROGRAM >FILE 2>&1` as the whole job. If its daemon has crashed and the next command comes from
  another PID namespace, the next job starts beside it. In the trials the job was seen with `sh -c 'PROGRAM >FILE 2>&1'`, with `dash` and with `bash` as `sh`, because a shell above it still had them.
- The same goes for the moment between the start of a job and the lock, before pueue has saved that the job runs.
- What a job has detached (`setsid`) without giving it an output of its own holds the lock too. It holds up the queue only if a job was running at the crash and the next command comes
  from another PID namespace. `qrun status` where the daemon ran gets the queue going, as the line says.
- A file system without locks: the daemon does not start there, because it needs one for `daemon.lock`. If only these locks fail, `locks` is removed, and all is as with an older qrun.

## Alternatives considered

- **Refuse every daemon of another PID namespace.** The simplest rule. It would lock out all agents in a sandbox with `--unshare-pid`, and it does not tell a container that
  runs from one that was replaced, so after a crash it needs the lock as well.
- **Refuse other containers also for the same folder.** Safer: a test run could use another compiler than its caller thinks. But it works today, so there is a line instead.
- **The daemon keeps its `/proc/self/mountinfo` in a file, and the command compares the paths in it.** Built first. The file goes stale without a mount: after `mv p p-old; mkdir p` on
  the host it still named `p`, and a new container got the files of the old folder. And it says nothing of the jobs that the next daemon finds in the queue.
- **One check for everything, when a job starts.** It would cover both points. But pueue has no place for it before the job runs, so the shell in front of each job would have to start
  qrun, on plain machines too. The user would hear of a wrong folder only after the wait, and `run` would have to tell apart the same command in two folders before it attaches.
- **A mark in the folder itself.** qrun writes nothing into a project, and some are mounted read-only.
- **Leave the queued jobs of another container until a daemon runs there again.** They would keep their place in the group, and nobody might ever start that container again.
- **`cancel` only says that something may go on.** Every `cancel` in a sandbox would say so, and the jobs would still overlap.
- **A lock on a descriptor of its own that all jobs inherit.** Built first, and it held as well. But a job would see one more open descriptor, and it sees nothing of qrun today
  (`a_job_does_not_notice_that_it_is_recorded`). `sudo` and the children of Python's `subprocess` close such a one, but keep stdout and stderr.
- **A lock for each record.** The shell that writes it cannot lock, and `flock` is not everywhere.
- **`getsid(N)`** to tell a hidden process group from the job: it counts in one PID namespace only.

## Consequences

- Not covered: `cancel` where the daemon itself sees the `/proc` of another PID namespace (started under `unshare --pid` without `--mount-proc`). It cannot find its own jobs, so what `timeout`
  runs goes on. After its crash the lock holds the next job.
- Not covered, for the next daemon only: a sandbox inside a container that shows the container's own `/`, but has a folder of its own such as `/tmp`, counts as that container. Two containers
  whose `/` is not `overlay` but a FUSE file system without a name (`fuse-overlayfs`) are told apart by a device number, so such a one loses the queued jobs from its own `/` when it is started again, with the line above.
- Open: a disk that gets the name which another one had counts as that one if the path is the same. And containers whose `/` is neither `overlay` nor `fuse-overlayfs` (Docker with its `btrfs`, `zfs` or `vfs` driver) count as
  a plain machine: snapshots are told apart, but after a restart of the machine not two copies of a disk whose names differ, and not two folders in memory, nor without a restart if each has a boot id of its own (systemd-nspawn, LXC).
- The queued jobs that are given up although their folder is the same are listed in the [daemon doc](../features/daemon.md#containers-and-sandboxes-that-share-a-queue).
- A container that was replaced by a new one goes on with the jobs whose folder is in a volume. Those in its own `/` are refused: that one is gone.
- Daemons of an older qrun have none of these files. Until such a one has ended, all is as before. An older command does not look at the files, and its jobs do not name their folder.
- pueue must have the output of a job open when it logs `Started task: `. It is pinned to an exact version, and tests fail if that changes.
- Containers without a common folder cannot share a queue. With a `QRUN_HOME` for each, their jobs can overlap.
- Updated: [daemon](../features/daemon.md) ("Containers and sandboxes that share a queue", "How it is launched", "Where `/proc` hides processes"), [run](../features/run.md),
  [cancel](../features/cancel.md), [architecture](../architecture.md), [installing](../installing.md).
