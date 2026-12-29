---
title: Name what a job runs as another user also where /proc hides it
status: open
milestone: 3. Released
priority: P3
area: daemon
created: 2026-12-29
raised-by: agent
owner: unassigned
branch:
rejections: 0
---

## Problem

On Linux with `hidepid` on `/proc`, a user does not see a process of another user, or one of their own with another primary group. If a job has
started one in a process group of its own, qrun does not find it. After a crash of the daemon the next job then starts beside it, without a word. Without
`hidepid` the line of `docs/features/daemon.md`, "After a crash", names it, and no job starts before it is gone.

Tried on 2026-12-29 in a container with `hidepid=2`, a user `bob` and a `root` without a password:
`qrun submit -- sh -c "timeout 25 su root --session-command='exec sleep 25'; true"`, `kill -9` of the daemon, `qrun run -- echo next`: `next` runs, `sleep 25`
lives. 1 of 1. With `timeout --foreground`, so in the group of the job, the line comes and no job starts, as it should.

`docs/features/daemon.md`, "Where `/proc` hides processes", says so. The code is `stop` in `src/tree.rs`, which knows only what `all` lists.

## Acceptance criteria

- [ ] After a crash, a process group that a process of the job led and that still exists holds up the next job and is named, also if nothing of it can be
      seen. Or a decision says why it stays as it is.
- [ ] No process gets a signal that does not get one now.

## Notes

- `kill(-GROUP, 0)` tells (EPERM) that the group of a leader that was ended still has somebody in it. `list_again` in `src/jobs.rs` does that for the
  group of the job.

## Log
