---
title: Do not let status --watch call the queue empty while a daemon it cannot reach runs a job
status: in-progress
milestone: 3. Released
priority: P3
area: cli
created: 2026-12-27
raised-by: agent
owner: loop-implementer
branch: 2026-12-27-watch-calls-a-lost-daemon-an-empty-queue
rejections: 0
---

## Problem

`status --watch` shows `qrun: queue empty (no daemon)` whenever nothing listens on the socket (`table` in `src/watch.rs`). If the daemon's folder was moved or deleted while it runs, that is wrong: its job
goes on. `qrun status` says so at the same moment and names the process, exit 2. `docs/features/status.md`, "Watching", has the line only for "without a daemon".

To see it, with a `QRUN_HOME` of your own: `qrun submit -- sleep 25`, 1.5 s later `mv "$QRUN_HOME/daemon" "$QRUN_HOME/moved"`, then `qrun status --watch` in a terminal, and `qrun status`.

The release does not have to wait for this: it takes a folder that was moved, and only a person who watches is misled.

## Acceptance criteria

- [ ] In that case the watch does not say that the queue is empty. It still starts no daemon, takes no lock and writes no file.
- [ ] Without any daemon the line is as documented.
- [ ] A test shows the first and fails without the change, and `docs/features/status.md` says what is shown.

## Notes

- `docs/research/2026-12-27-what-0-2-0-fixes-for-good.md`, part 5. launchd knows the process on macOS, `src/lost.rs` finds it on Linux.

## Log

- 2026-12-27: filed by the research turn on the pueue boundary.
