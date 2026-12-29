---
title: Use no folder of another user, and let no other user hold the lock
status: in-progress
milestone: 3. Released
priority: P2
area: daemon
created: 2026-12-29
raised-by: agent
owner: loop-implementer
branch: 2026-12-29-other-users-can-get-into-the-queue
rejections: 0
blocked-by: 2026-12-27-lock-file-deleted-while-in-use.md
---

## Problem

Two ways for another user of the machine, both tried in a container with two ordinary users.

**They can run commands as you.** `docs/using.md` recommends `QRUN_HOME` "to keep a trial apart", so people name something in `/tmp`. If somebody else has made `/tmp/q/daemon` first, qrun uses it without a look at its owner, starts the daemon as you
on the queue file that lies there, and runs the jobs in it. They can also read the environment of your unfinished jobs in `state.json`. 3 of 3, exit 0, no warning. Not affected: the default folders in a home of your own.

**They can stop your queue without a word.** `flock -x /home/you/.cache/qrun/lock sleep 60` needs only the right to read. `~/.cache/qrun` is made with mode 0755 and `lock` with 0644, and `run`, `submit` and `cancel` then hang and print nothing. 3 of 3. It
takes a home folder that others may enter.

## Acceptance criteria

- [ ] If `QRUN_HOME`, the daemon's folder or the cache folder exists and belongs neither to the caller nor to root, a command that needs it ends with one line that names the folder and its owner, exit 2, and touches nothing in it.
- [ ] What that means for root in a container on a folder of the host that belongs to an ordinary user is tried and written down, with the way out. qrun knows daemons in containers that share a folder (`docs/features/daemon.md`).
- [ ] `lock` is made with mode 0600, and an existing `lock` that belongs to the caller gets that mode. Another user can then not lock it.
- [ ] A folder `~/.cache/qrun` that qrun makes has mode 0700. One that is there keeps its mode, as decided for `logs/` (`2026-12-29-saved-logs-can-be-read-by-other-users.md`, log).
- [ ] Tests for the modes, and for the choice by owner in a function of its own. By hand in a container: both attacks above.
- [ ] `docs/using.md` says that `QRUN_HOME` belongs in a folder that only you can write to; `docs/features/daemon.md`, "Errors", has the line.

## Notes

- `open_lock` and `create_private_dir` in `src/daemon.rs`. `2026-12-27-lock-file-deleted-while-in-use.md` does not change this (its review, 2026-12-29): the file in the cache is still locked first and without a limit. This ticket builds on that branch.
- It is best done before the first release: later, the folders of users are there already.
- How long a command waits for the lock and what it says then is `2026-12-29-a-command-waits-for-the-lock-without-a-word.md`.
- Same functions as `2026-12-29-daemon-writes-into-a-folder-that-took-its-place.md`: one after the other.

## Log

- 2026-12-29: filed from the bug hunt before the first release (`docs/research/2026-12-29-bug-hunt-before-the-first-release.md`).
