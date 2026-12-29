---
title: Add qrun pause and qrun resume, so that nothing new starts until the user says so
status: draft
milestone: the one after 3. Released
priority: P2
area: cli
created: 2026-12-29
raised-by: human
owner: unassigned
branch:
rejections: 0
---

## Problem

Somebody who needs a quiet machine for a while (a call, a recording, a measurement by hand) can only cancel the jobs that wait, and has to queue them again later. There is no way to say "let this one finish, then
start nothing until I say so".

Asked for and approved by the human on 2026-12-29, for right after 0.2.0; it does not hold the first release up. It is a draft until the next milestone is in `ROADMAP.md`: the ticket then gets
its name and goes to `open/`.

## Acceptance criteria

- [ ] After `qrun pause` running jobs go on to their end and no other job starts. `qrun resume` lets the queue go on in the order it had, within the limits of the groups.
- [ ] Both are for the whole queue, also for a group that is first used during the pause. With `-g GROUP` they are for that group only. What `resume -g` does while the whole queue is paused is decided and written down.
- [ ] `qrun pause --for 1h` ends by itself, also if no qrun command is called at that time.
- [ ] `run` and `submit` still queue jobs during a pause, and `cancel` and `log` work as before. `wait` and `run` go on waiting, and say in one line that the queue is paused, since when, and how it is resumed.
- [ ] `status` says it at the top, `--json` has it in a form that breaks no script that reads it today, and `--watch` shows it.
- [ ] Nothing but `resume` or the end of `--for` lifts a pause: no other command, no crash or restart of the daemon, no restart of the machine and no upgrade. A group that pueue has paused after a crash is still resumed as today.
- [ ] A `pause` or `resume` that is killed at any moment leaves the queue either paused or running, and `status` tells the truth. No job is lost.
- [ ] A second `pause`, and a `resume` without a pause, get one clear line and change nothing. The exit codes are written down in the docs.
- [ ] The help says that both are for a person. The block for agents (`qrun instructions`) does not name them.
- [ ] A feature doc says all this, and each behaviour has a test.

## Notes

By reading the code on 2026-12-29; nothing was tried:

- pueue can pause a group and let its running jobs finish (`PauseRequest` with `wait`). `pause` in `src/pueue.rs` uses the request for a single task today.
- `ready` and `ensure_for_job` in `src/daemon.rs` resume every paused group, because "qrun never pauses one": pueue pauses the groups that held unfinished jobs when its daemon stopped. So qrun needs a record of its own of what the user
  has paused. The order matters after a crash: no job may start between the start of the daemon and the look at that record.
- An older qrun beside the new one knows no such record and would lift the pause with its next command. Say it in the docs, or find a way that holds there too.
- Somebody has to end a `--for` when no command is called: the hidden daemon has a loop of its own for its idle end. That end must not come while jobs wait in a paused queue.
- A running job that calls `qrun run` for another group waits until the pause ends, and so does not finish. Decide whether that gets a line of its own.
- Plan it together with `2026-12-29-bump-a-waiting-job.md`: both change what `status` and the waiting commands say about the order.

## Log

- 2026-12-29: filed at the human's request.
