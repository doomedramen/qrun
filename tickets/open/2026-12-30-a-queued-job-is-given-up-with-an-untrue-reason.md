---
title: Give a true reason when a queued job is given up although its folder may be the same
status: open
milestone: 4. After the release
priority: P3
area: daemon
created: 2026-12-30
raised-by: agent
owner: unassigned
branch:
rejections: 0
---

## Problem

When a new daemon takes over, it gives up queued jobs whose folder it cannot tell from another one. The line always says the same (`OTHER_FOLDER` in `src/jobs.rs`): `the daemon that ran when this was queued has
ended, and the one that runs now is in another container or sandbox, or outside of one, where this is another folder; run the command again`.

That is not true in the cases where qrun is only in doubt. The first one: a single container whose `/` is `fuse-overlayfs` (some rootless Podman and Docker) is started again, and its jobs from its own `/` are given up. No other
container is there, and the folder is the same one. The others are in [the daemon doc](../../docs/features/daemon.md#containers-and-sandboxes-that-share-a-queue), "Queued jobs that are given up".
An agent that reads the line looks for a second container. Its advice is still right.

Found by the second review of 2026-12-29-containers-that-share-a-queue-overlap, by reading the code. Nobody has tried `fuse-overlayfs`.

## Acceptance criteria

- [ ] The line is true in each case that the daemon doc names, for example because it says that the folder may be another one.
- [ ] Tried once in a container with `fuse-overlayfs` as its `/`, started again with a job in the queue.
- [ ] The line in the daemon doc is the same as in the code.

## Notes

- Code: `Folder::is_other` in `src/place.rs`, `give_up_elsewhere` in `src/jobs.rs`.
- [Decision](../../docs/decisions/2026-12-30-containers-share-a-queue-only-with-the-same-folder.md), point 2 and the table.

## Log

- 2026-12-30: filed.
