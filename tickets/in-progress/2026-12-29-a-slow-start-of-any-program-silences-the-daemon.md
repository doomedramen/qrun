---
title: Keep the daemon answering on macOS while some other program is slow to start
status: in-progress
milestone: 3. Released
priority: P2
area: daemon
created: 2026-12-29
raised-by: agent
owner: loop-implementer
branch: 2026-12-29-a-slow-start-of-any-program-silences-the-daemon
rejections: 0
---

## Problem

On macOS the daemon lists all processes with `sysctl KERN_PROC_ALL` (`platform::all` in `src/tree.rs`). That call waits while any program on the machine is held up in its start, for example by the system's scan
of a newly written program, which can take minutes. Until then the daemon answers nobody: `run` and `wait` end with exit 2 although the job is well, and the log says falsely "the next job runs beside it".

Seen in the bug hunt before the first release, which had no overlap, no lost and no doubled job in 15,480 random ones: once a silence of 128 s with jobs that were ok. A watcher caught the call blocked for 4.25 s
by one starting process. A stand-in that delays the call gives the same exit 2 and the same line in the log. That the 128 s had this cause is a conclusion.

P2, and before the release: newly built programs are what qrun's users run all day, and exit 2 for a job that is well is what an agent answers with a second start.

## Acceptance criteria

- [ ] The daemon answers within its usual time while another program is held up in its start, shown with a stand-in for the slow call or a real one.
- [ ] The list of processes is as complete as before for what it is used for (which processes belong to a job), also for processes that begin or end while it is made, and for processes of other users.
- [ ] No line in the log says that the next job runs beside something when that is not known.
- [ ] Nothing on Linux changes.
- [ ] A test fails without the change and does not depend on load.

## Notes

- Smallest fix the hunter saw, not tried: build the list from `proc_listpids` and `proc_pidinfo`, which answered during the block.
- `docs/decisions/2026-12-24-which-processes-belong-to-a-job.md`.

## Log

- 2026-12-29: filed from the bug hunt and claimed by the orchestrator.
