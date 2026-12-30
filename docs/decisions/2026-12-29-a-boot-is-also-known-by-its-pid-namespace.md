# Where `/proc/1/stat` is hidden, a boot is known by the machine's boot id and the PID namespace

| Field | Value |
|---|---|
| Date | 2026-12-29 |
| Made by | agent |
| Ticket | 2026-12-29-hidden-proc-lets-a-cancelled-job-go-on.md |
| Status | to review; for a daemon that keeps a lock, point 4 of the decision and the last case under "Consequences" are overturned by 2026-12-30-containers-share-a-queue-only-with-the-same-folder.md: the lock says whether a job of another PID namespace is gone |

## Decision

On Linux the directory of a daemon in `jobs/` is named `BOOT.FAMILY.SPACE.PID`, not `BOOT.FAMILY.PID`
([before](2026-12-24-end-jobs-of-a-dead-daemon.md)). On macOS nothing changes.

- `BOOT` stays as it was: the machine's boot id and the start of the first process, which tells one start of a container from the next. It is
  `unknown` where `/proc/1/stat` is hidden (`hidepid`).
- `SPACE` is the boot id and the number of the PID namespace, from the text of the link `/proc/self/ns/pid` (`pid:[N]`). Every process may read both. If one cannot be read,
  the name has no such part.

**Whether the records are of this boot**, by what both the writer and the reader know:

1. If `BOOT` differs, the system was started again or it is another container. No process of those jobs is here, and nothing gets a signal. The same holds
   if `BOOT` cannot be compared and `SPACE` differs, unless it is the same machine (the boot id in it) and a process lives that started no later than the
   newest record of that daemon, or older ones cannot be seen (below).
2. If `BOOT` is the same, it is this boot, as before, unless `SPACE` differs.
3. If only `SPACE` can be compared and is the same, it is this boot
   - on the machine itself, whose namespace has a number of its own that is never given again (4026531836);
   - in a container, if a process lives that started no later than the newest record of that daemon.
4. If only the namespace is another one, nothing gets a signal, and no job starts before the job is gone. The family (the session of the dead daemon) still
   counts, so a process group of somebody else with the number of the job holds nothing up.
5. Otherwise it is not known: nothing gets a signal, and no job starts before the group is gone, as before.

**A `/proc` from outside.** If the link `/proc/self` is not the process's own number, `/proc` belongs to another PID namespace, as under
`unshare --pid --fork`. If `SPACE` is not the same either:

- No number in the records can be used here, not by the user either. The line says to run `qrun status` outside of the namespace, not to `kill`.
- If `/proc/1/stat` is hidden too, an empty list proves nothing, and `kill(-N, 0)` asks in the wrong namespace. Then no job of that daemon that had not
  finished counts as gone, unless the boot id is another one, so no job starts. Where `/proc/1/stat` can be read, the list is taken for complete (one exception: see the
  [daemon doc](../features/daemon.md#where-proc-hides-processes)), and an empty one is believed: otherwise a command from inside would stop for a job that is gone.

## Why

- Jobs must not overlap, and no other process may be ended (priority 1 in [goals](../goals.md)). With `BOOT` alone neither `cancel` nor the next daemon
  knew a job on a machine with `hidepid`.
- Two marks side by side, because of two processes of one user only one may be allowed to read `/proc/1/stat` (the `gid=` of the mount,
  `CAP_SYS_PTRACE`). With one mark that is made of what can be read, each would take the records of the other for those of an earlier boot,
  leave the job alone and start the next one.
- The kernel gives the number of a namespace that has ended to a new one, and the boot id in a container is that of the machine. So a container that was
  started again can have the same `SPACE`, with new processes under the old numbers. All of them started later than any record from before. One that
  did not shows that the container is still the same one. The job's own first process is such a process, so `cancel` always has it.
- `BOOT.FAMILY` first and `PID` last, because an older qrun takes the first two parts and the last one. It reads the new names as it reads its own, and
  a new qrun reads the old ones.

- Another namespace alone does not say that the jobs are gone. A command under `unshare --pid --fork` has one of its own and still sees the jobs in the
  `/proc` from outside: the next job would start beside the old one. The numbers in the records are those of
  the other namespace, so nothing gets a signal by them either.
- That is so the other way round as well: a namespace that has ended took its daemon and its job with it, and outside its numbers belong to others. Without the
  family the line would tell the user to end these.
- The text of the link and not `stat`: by the public source of gVisor (releases 20240513 and 20250127, not run), `stat` gives another inode at each look there.

**A hidden process that the job has started outside its process group** holds up the next job after a crash, and its group is named. Before the first signal
that ends anything, qrun asks the kernel for the children of each stopped process of the job (`/proc/PID/task/TID/children`), which `hidepid` does not
filter, and whether one that is not in `/proc` still runs (`pidfd_open` and `poll`, which need no right to it). It gets no signal. All of the job stays stopped,
because the hidden process is found only by the one that has started it.

- The group is named and not the process: what a hidden `su` or `sudo` has started is in the group and cannot be found once that one is ended.
- After `cancel` nothing changes: what cannot be ended goes on there too without `hidepid`.

## Alternatives considered

- **Ask with `kill(-GROUP, 0)` whether somebody is left, once the group's leader is ended.** The answer is yes, not EPERM, as long as the leader is
  there with its exit code only, so until its stopped parent has ended as well. Then nothing is left by which the next command could know of the group, and it
  would start the job after all. It would need a record of its own on the disk.

- **`SPACE` in the place of a `BOOT` that is hidden.** The third point under "Why", and an older qrun would take it for another boot.
- **`btime` in `/proc/stat`.** It moves with the clock, and in a container it is that of the machine.
- **The boot id alone.** After a restart of a container, only the start of the first process would tell a job from others, and that one can have ended.
- **The inode of a `pidfd` of process 1**, which is never given again. Only since Linux 6.9; before, all have the same number.
- **Take the same `SPACE` for the same boot in a container too.** What has ended its first process is told by its group and session alone. After
  a restart both numbers can be those of others.

## Consequences

- One case is left in a container with `hidepid`: the daemon was killed, the first process of its job has ended since, what that has started lives on, and
  the user has no process that is older than the job. Then the next command names the group and starts no job before it is gone.
  The same line comes after a restart of such a container if its `SPACE` is the same again and a process group of somebody else, whose first process
  has ended, has got the old number.
- A daemon of an older qrun that runs with `hidepid` has only the old name, `unknown.FAMILY.PID`. For its jobs all is as before until it has ended.
- After a crash, a setuid program that the user may end is named too if it runs outside the job's process group, although without `hidepid` it is ended. It can
  have started what the user may not end.
- Two containers with `hidepid` that share a `QRUN_HOME`: a process group in the one that has the number of a job in the other can hold up the next job there.
  It gets no signal. Before this decision it was so too.
- Updated: [daemon](../features/daemon.md) ("Where `/proc` hides processes").
