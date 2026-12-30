---
title: A first start on a full disk does not say why
status: open
milestone: 4. After the release
priority: P3
area: daemon
created: 2026-12-29
raised-by: agent
owner: unassigned
branch:
rejections: 0
---

## Problem

At a first start `daemon.log` is new and on the same full disk, so the daemon's reason (`cannot lock`, `cannot make the daemon's secret`,
`cannot write the daemon's config`: `No space left on device`) is lost. The command says only `it ended at once (exit status: 125)`, with an empty log.
Seen 9 of 9 on a full tmpfs in a container without systemd, in the review of `2026-12-29-an-empty-secret-closes-the-queue-for-good.md`.

That line is the one of a detached daemon. On macOS, where launchd starts it, the command says `no answer in 10s: cannot connect to .../socket: No such file or
directory` after 10 seconds. Tried once, not with a full disk but with a `daemon.log` that keeps nothing (a link to `/dev/null`) and a daemon
that fails (a folder named `pueue.yml`).

`docs/features/daemon.md`, "Errors", promises the reason.

## Acceptance criteria

- [ ] When the daemon cannot start because the disk is full and `daemon.log` cannot take the reason, the line names the full disk, on macOS and on Linux.
- [ ] A test shows it, and fails without the change.
- [ ] `docs/features/daemon.md` says it.

## Notes

- One way: when the log has nothing new, try a small write in the daemon's folder, and name the disk if that fails with ENOSPC.
- `launch_and_wait` in `src/daemon.rs`, `no_daemon` in `src/launch.rs`.

## Log

- 2026-12-29: filed.
