---
title: Make a new shared_secret when the old one is empty, and say what to do when it is missing
status: in-progress
milestone: 3. Released
priority: P2
area: daemon
created: 2026-12-29
raised-by: agent
owner: loop-implementer
branch: 2026-12-29-an-empty-secret-closes-the-queue-for-good
rejections: 0
---

## Problem

If the disk is nearly full when qrun is used for the first time, `daemon/shared_secret` can be left with 0 bytes. From then on every command ends after 10 seconds with exit 2, also when there is room again and after a restart of the daemon:

`qrun: the daemon is not available: no answer in 10s from process N: I/O error while reading request size header:, failed to fill whole buffer, log ...`

Nothing says what to do. The cure is to stop the daemon and delete the file. pueue makes it only if it is missing (`init_shared_secret` in `pueue-lib`), and does not remove it when the write fails.

To see it: stop the daemon of a `QRUN_HOME` of your own, `: >"$QRUN_HOME/daemon/shared_secret"`, `qrun run -- echo hi`. Repeated for this ticket, 1 of 1. That a full disk leaves the file empty was shown with a library that plays one, not with a real one.
A power cut soon after the first start could do it too (by reading only).

A **missing** file is a smaller case of the same: if it is deleted while the daemon lives, the line names the file but not the `kill` that `docs/features/daemon.md`, "Errors", promises for deleted files, and the daemon never ends when idle, because it asks
itself through that file.

## Acceptance criteria

- [ ] A daemon that starts and finds `shared_secret` empty has a new one made. The test with an empty file fails without the change.
- [ ] If the file is missing while a daemon lives, the line says how to end that daemon, as for a missing socket (`unreachable` in `src/daemon.rs`), and a test shows it.
- [ ] `docs/features/daemon.md` says both.

## Notes

- `run`, after `lifetime_lock` and before pueue starts; `launch_and_wait` for the second. Both in `src/daemon.rs`.
- Same functions as `2026-12-29-daemon-writes-into-a-folder-that-took-its-place.md` (`run`) and `2026-12-29-a-daemon-killed-while-it-starts-is-not-started-again.md` (`launch_and_wait`).

## Log

- 2026-12-29: filed from the bug hunt before the first release (`docs/research/2026-12-29-bug-hunt-before-the-first-release.md`).
