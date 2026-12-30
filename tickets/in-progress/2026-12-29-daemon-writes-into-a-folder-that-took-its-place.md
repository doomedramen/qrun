---
title: Keep a daemon whose folder was moved from writing into another queue
status: in-progress
milestone: 3. Released
priority: P2
area: daemon
created: 2026-12-29
raised-by: agent
owner: loop-implementer
branch: 2026-12-29-daemon-writes-into-a-folder-that-took-its-place
rejections: 0
blocked-by: 2026-12-27-lock-file-deleted-while-in-use.md
---

## Problem

A daemon opens `state.json`, `task_logs/` and `jobs/` by path for as long as it lives. If its folder is moved and there is a folder at that path again, it writes into that one.

**A job runs twice** (3 of 3 by the hunter, and once more for this ticket, macOS), with a `QRUN_HOME` of your own in `$Q`:

1. `qrun submit -- sleep 14`, then `qrun submit -- sh -c 'date >>/tmp/starts'`; `mv $Q $Q-old`.
2. `qrun submit -- true` ends with exit 2 and `process N still runs as the daemon, but cannot be reached`, as documented. But it has made `$Q/daemon` again.
3. When the `sleep` ends, the old daemon saves its whole queue there and dies.
4. `qrun status` in `$Q` runs the second job, and `QRUN_HOME=$Q-old qrun status` runs it again: `/tmp/starts` has two lines.

**A queue is lost and a result is wrong** (1 of 1). `QRUN_HOME` is a link; jobs are queued; the link is turned to another folder and jobs are queued there. The first daemon overwrites the queue of the second. After the second one was killed,
its waiting job was gone without a word, and `wait` for its killed job printed `ok (exit 0)`, the result of a job of the first.

P2 and not P1: the effect is the worst there is, but it takes a folder that is moved, or a link that is turned, while its daemon lives.

## Acceptance criteria

- [ ] After the steps above the second job runs once. No command makes the daemon's folder again while a daemon that was started for this path still lives and is known (launchd, or `/proc` on Linux).
- [ ] With a `QRUN_HOME` that is a link and is turned to another folder, neither daemon writes into the folder of the other.
- [ ] If a person makes the folder again by hand, the old daemon does not save its queue there either, or the docs name this as the case that is left, and the log says what the guard would cost.
- [ ] Tests for the first two. `docs/features/daemon.md` says what happens to the queue when the folder is moved.

## Notes

- Places in `src/daemon.rs`: `settings` and `run` take each path from `config::daemon_dir()`; `start` makes the folder. **`lock` makes it too** since `2026-12-27-lock-file-deleted-while-in-use.md`, before anybody has asked for a living daemon. That is why
  this ticket waits for it.
- For the link: resolve the path once when the daemon starts, for all its files. The launchd label is made from the resolved path already.
- `idle` compares the daemon's own lock file with the one at the path; the same look before a save would cover the third criterion, but pueue does the saving.
- Same functions as `2026-12-29-other-users-can-get-into-the-queue.md` (`lock`, `start`) and `2026-12-29-an-empty-secret-closes-the-queue-for-good.md` (`run`): one after the other.

## Log

- 2026-12-29: filed from the bug hunt before the first release (`docs/research/2026-12-29-bug-hunt-before-the-first-release.md`).
