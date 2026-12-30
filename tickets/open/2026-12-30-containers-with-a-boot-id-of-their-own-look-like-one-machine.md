---
title: Tell containers with a boot id of their own from one machine that was started again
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

Containers whose `/` is not an overlay and that have a boot id of their own (systemd-nspawn, LXC) look to the next daemon like one machine that was started again. Such a machine keeps its queued jobs in doubt. So a job that was
queued from a folder in memory, such as `/tmp/x`, or from a copy of a disk can run in the folder of the other container at that path, and ends `ok (exit 0)` with the wrong files.

Seen by the third review of 2026-12-29-containers-that-share-a-queue-overlap with `unshare`, another `boot_id` and a private `/tmp`: a job queued in `/tmp/csx-t` printed the file of the other one, `ok (exit 0)`.
Not tried with real nspawn or LXC. It is older than the last change of that ticket.

## Acceptance criteria

- [ ] Tried with two real containers of systemd-nspawn or LXC that share a `QRUN_HOME`; the log has the commands.
- [ ] A job queued in one does not run in a folder in memory of the other, or the decision says why that stays open.
- [ ] A machine without containers still keeps its queued jobs when it is started again, also those from `/tmp`.
- [ ] "Not covered" in `docs/features/daemon.md` says what holds then.

## Notes

- Code: `Folder::is_other` in `src/place.rs` (`no_container`, `same_boot`).
- [Decision](../../docs/decisions/2026-12-30-containers-share-a-queue-only-with-the-same-folder.md), "Open" under "Consequences".

## Log

- 2026-12-30: filed.
