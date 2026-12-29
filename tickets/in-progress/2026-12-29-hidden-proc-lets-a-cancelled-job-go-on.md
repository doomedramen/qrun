---
title: End a cancelled job as a whole also where /proc hides other users' processes
status: in-progress
milestone: 3. Released
priority: P1
area: daemon
created: 2026-12-29
raised-by: agent
owner: loop-implementer
branch: 2026-12-29-hidden-proc-lets-a-cancelled-job-go-on
rejections: 0
---

## Problem

Shared and hardened Linux machines mount `/proc` with `hidepid=1` or `2`, so that a user sees only their own processes. There:

- **A cancelled job goes on beside the next one.** `qrun submit -- timeout 60 sh -c 'while :; do echo A >>~/tr; sleep 0.2; done'`, `qrun cancel ID` (says `cancelled`, exit 0), then another job: the loop writes during all of it. 3 of 3 with
  `hidepid=2` and an ordinary user, 0 of 1 without.
- **A crash closes the queue.** After `kill -9` of the daemon while a job runs, each command ends with exit 2, `cannot tell whether process group 32 is a job of a daemon that died; no job starts before it is gone`, until that job ends by itself or
  somebody kills it. 2 of 2; without `hidepid` the next command ends the job and goes on.

`boot` in the Linux part of `src/jobs.rs` reads `/proc/1/stat`, which is hidden. So the boot is `unknown`, `family_of` knows no family, `whose` says `Unknown`, and `Running::at` finds no job: `cancel` ends only the process group, and `take_over`
ends nothing. `docs/features/daemon.md`, "The processes of a job", promises the opposite, without a word about such machines.

P1: jobs overlap, each time, in a lasting setting of the servers that several people share.

## Acceptance criteria

- [ ] With `hidepid=2` and an ordinary user, both cases behave as without it. Tried in a container; the log has the commands.
- [ ] After a restart of the machine, and of a container, an old record is still not taken for a live job, and no process that is not the job's gets a signal.
- [ ] Two processes of one user of which only one may read `/proc/1/stat` (`gid=` of the mount, `CAP_SYS_PTRACE`) do not take each other's records for those of an earlier boot. That would leave the job running and start the next one.
- [ ] Unit tests for the name of the boot and for `family_of` with each form of it. `docs/features/daemon.md` says what holds where `/proc` cannot be used at all.

## Notes

- The hunter's idea: where `/proc/1/stat` cannot be read, use the boot id with the inode of `/proc/self/ns/pid`; both are open to everybody. By reading only: the kernel gives these inode numbers out again, so a restarted container could get the
  same one. Then only the start time in the record tells the processes apart (`whose`, `newer`).
- The name of the folder in `jobs/` is `BOOT.FAMILY.PID`, and `family_of` takes any difference in `BOOT` for a restart. That is the danger in the third criterion.
- No other ticket touches these functions (`boot`, `family_of`, `Running::at` in `src/jobs.rs`).

## Log

- 2026-12-29: filed from the bug hunt before the first release (`docs/research/2026-12-29-bug-hunt-before-the-first-release.md`).
