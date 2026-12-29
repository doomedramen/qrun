---
title: Say what helps when launchd refuses a folder on a volume that ignores owners
status: open
milestone: 3. Released
priority: P3
area: daemon
created: 2026-12-29
raised-by: agent
owner:
branch:
rejections: 0
blocked-by:
---

## Problem

macOS mounts many external disks so that it ignores the owners of files. With `QRUN_HOME` (or the home folder) on such a volume no daemon starts, and the line does not say why:

`qrun: the daemon is not available: launchd refuses to start the daemon (Bootstrap failed: 5: Input/output error), log ...`, exit 2.

Tried on 2026-12-29 with an image made by `hdiutil create -size 20m -fs APFS`: attached with `-owners off` it fails each time (2 folders, and once with the version of `main`), with `-owners on` it works.
Very likely launchd does not take a `launchd.plist` whose owner it cannot trust.

## Acceptance criteria

- [ ] On such a volume a command either starts the daemon, or ends with one line that names the reason and what helps (a folder on another disk).
- [ ] `docs/features/daemon.md`, "Errors", says it.

## Notes

- `launch_and_wait` in `src/daemon.rs`, `src/launch.rs`. `statfs` has the flag `MNT_IGNORE_OWNERSHIP`.
- See also `2026-12-29-error-lines-that-do-not-name-the-cure.md`.

## Log

- 2026-12-29: found while working on `2026-12-29-other-users-can-get-into-the-queue.md`.
