---
title: Keep the daemon answering while pueue kills a group whose program is held in its start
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

On macOS `kill` comes back from a process in the middle of its start only when that is over
([decision](../../docs/decisions/2026-12-29-the-list-of-processes-on-macos-waits-for-none-of-them.md), point 6). qrun's own signals have a time limit. The last one of a `cancel`
is pueue's, to the job's process group, without a limit and with its lock held: until it comes back the daemon answers nobody.

By then qrun has killed what starts the program. In the trials, where the start waited for a FIFO, that ended the start. Whether it also ends one that the system holds up to scan
the program is not known. If not, the daemon is silent until the scan is over, which can take minutes. Read and concluded, not seen.

## Acceptance criteria

- [ ] It is known whether a start that the system holds up for a scan ends when what starts it is killed, or that this could not be found out, with what was tried.
- [ ] If it does not end: the daemon answers within its usual time meanwhile, and no other job takes the place before the process is gone, or a decision says why not.

## Notes

- A change of pueue itself is not ours. `cancel` could wait before it asks the daemon, while something of the group is still held up.

## Log

- 2026-12-29: filed from the review of `2026-12-29-a-slow-start-of-any-program-silences-the-daemon`.
