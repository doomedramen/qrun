# Where `/proc/1/stat` is hidden, a boot is known by the machine's boot id and the PID namespace

| Field | Value |
|---|---|
| Date | 2026-12-29 |
| Made by | agent |
| Ticket | 2026-12-29-hidden-proc-lets-a-cancelled-job-go-on.md |
| Status | to review |

## Decision

On Linux the directory of a daemon in `jobs/` is named `BOOT.FAMILY.SPACE.PID`, not `BOOT.FAMILY.PID`
([before](2026-12-24-end-jobs-of-a-dead-daemon.md)). On macOS nothing changes.

- `BOOT` stays as it was: the machine's boot id and the start of the first process, which tells one start of a container from the next. It is
  `unknown` where `/proc/1/stat` is hidden (`hidepid`).
- `SPACE` is the boot id and the number of the PID namespace (the inode of `/proc/self/ns/pid`). Every process may read both. If one cannot be read,
  the name has no such part.

**Whether the records are of this boot**, by what both the writer and the reader know:

1. If either mark differs, the system was started again or it is another container. No process of those jobs is here, and nothing gets a signal.
2. If `BOOT` is the same, it is this boot, as before.
3. If only `SPACE` can be compared and is the same, it is this boot
   - on the machine itself, whose namespace has a number of its own that is never given again (4026531836);
   - in a container, if a process lives that started no later than the newest record of that daemon.
4. Otherwise it is not known: nothing gets a signal, and no job starts before the group is gone, as before.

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

## Alternatives considered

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
- Updated: [daemon](../features/daemon.md) ("Where `/proc` hides processes").
