---
title: Name what a job runs as another user also where /proc hides it
status: done
milestone: 3. Released
priority: P2
area: daemon
created: 2026-12-29
raised-by: agent
owner: loop-implementer
branch: 2026-12-29-hidden-proc-lets-a-cancelled-job-go-on
rejections: 0
---

## Problem

On Linux with `hidepid` on `/proc`, a user does not see a process of another user, or one of their own with another primary group. If a job has
started one in a process group of its own, qrun does not find it. After a crash of the daemon the next job then starts beside it, without a word. Without
`hidepid` the line of `docs/features/daemon.md`, "After a crash", names it, and no job starts before it is gone.

Tried on 2026-12-29 in a container with `hidepid=2`, a user `bob` and a `root` without a password:
`qrun submit -- sh -c "timeout 25 su root --session-command='exec sleep 25'; true"`, `kill -9` of the daemon, `qrun run -- echo next`: `next` runs, `sleep 25`
lives. 1 of 1. With `timeout --foreground`, so in the group of the job, the line comes and no job starts, as it should.

The review of the branch that made jobs known under `hidepid` tried the same with `main`: there the crash stopped with exit 2, on the branch the next job started
beside the old one (1 of 1 each). `timeout 600 sudo ...` below a shell should be enough (tried with `su`).

`docs/features/daemon.md`, "Where `/proc` hides processes", says so. The code is `stop` in `src/tree.rs`, which knows only what `all` lists.

## Acceptance criteria

- [x] After a crash, a process group that a process of the job led and that still exists holds up the next job and is named, also if nothing of it can be
      seen. Or a decision says why it stays as it is.
- [x] No process gets a signal that does not get one now.

## Notes

- `kill(-GROUP, 0)` tells (EPERM) that the group of a leader that was ended still has somebody in it. `list_again` in `src/jobs.rs` does that for the
  group of the job.

## Log
- 2026-12-29: P2 by the review of 2026-12-29-hidden-proc-lets-a-cancelled-job-go-on, and done on that branch, because the branch would otherwise turn a loud stop
  into a silent overlap. Not with `kill(-GROUP, 0)`: that gives 0 and not EPERM while the ended leader waits for its stopped parent, and once that has ended too,
  nothing is left by which the next command knows of the group. Instead `hidden` in `src/tree.rs` asks the kernel for the children of the stopped processes
  (`/proc/PID/task/TID/children`) before anything is ended. A hidden one outside the job's group that still runs (`pidfd_open`, `poll`) holds up the next job, and its
  group is named. No signal was added. Evidence in the log of that ticket. After `cancel` such a program goes on, as it does without `hidepid`.
