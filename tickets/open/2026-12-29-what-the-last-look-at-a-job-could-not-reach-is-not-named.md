---
title: Name a process group that never came to rest when the time to end a job is up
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

`stop` in `src/tree.rs` looks at the processes of a job until nothing in its process groups is unknown. If that does not happen within the 3 seconds that a job gets, it
returns what it has found. If all of that has ended, `end_rest` says that nothing is left, although a group may go on. Then the next job starts beside it, also after a crash, and no line
names the group. Found by reading. It was never seen: each look stops the group again, and has a good chance to be the last.

## Acceptance criteria

- [ ] If the time is up and a group that the job leads still has a process in it that is not known, `end_rest` returns it as one that cannot be ended, so that it is named, and after a crash no job starts beside it.
- [ ] A group in another session is still left alone.

## Notes

- [Decision](../../docs/decisions/2026-12-29-a-process-on-macos-is-stopped-once-no-call-is-under-way.md); `docs/features/daemon.md`, "What a job leaves running".
- For a chain it is not enough that `end_rest` returns a process: `still_there` drops `Stays::Process` as soon as that one has ended. The group has to be kept and named (`Stays::Group`).

## Log

- 2026-12-29: filed from `2026-12-29-two-processes-of-a-cancelled-job-were-left-on-macos.md`.
- 2026-12-30, from `2026-12-29-four-unit-tests-fail-on-a-busy-mac.md`: now seen, once in 24 rounds on macOS, with the daemon held by SIGSTOP for 4 seconds in the middle of ending what a job had left. A chain of
  processes in a process group of its own went on beside the next job. The log named only the job's own group. How to repeat it: `2026-12-30-what-a-job-leaves-gets-one-signal-when-the-time-is-up.md`.
