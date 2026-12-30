---
title: End what a finished job has left also when the 3 seconds went by without the daemon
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

The daemon has 3 seconds to end what a finished job has left (`END_LIMIT` in `src/jobs.rs`), by the clock. If it does not get to run in that time, for example because it is stopped or the machine is
overloaded, the time is up at its next step, and qrun gives up although it could end everything: `end` sends the job's process group one last SIGKILL, and `still_there` then only looks for half a second.
A process group in which each process starts the next one and ends can outlive one SIGKILL on macOS. It goes on beside the next job. The log says so (`cannot end process group N, which a finished job has left
running; the next job runs beside it`), but the caller is not told, and nothing about that group is impossible to end.

Shown on macOS on 2026-12-30 with a daemon of its own: held with SIGSTOP for 4 seconds, 0 to 20 ms after it had stopped the first process of what a job had left. In 5 of 24 rounds such a chain went on when the
next job of the group started, each time with the line in the log. A `cancel` that was held in the same way left nothing in 25 rounds. Without the SIGSTOP nothing was left either, also with 8 busy processes and a
program held in its start (16 jobs that ended, 12 that were cancelled). So it takes a rare moment and a rare job; hence P3.

## Acceptance criteria

- [ ] What can be ended in the job's own process group is ended before the next job starts, also if the daemon did not run for the whole 3 seconds in the middle of it, or the ticket log says why that is not worth its price.
- [ ] What cannot be ended still holds up the daemon no longer than `docs/features/daemon.md` says, or that page and a decision say the new limit.
- [ ] A test fails without the change and does not depend on load.

## Notes

- To see it: a job `c() { echo x >>MARKS; [ $SECONDS -lt 40 ] && c & }; (c) & sleep 0.4` for `bash`, next to some `sleep 300 &`. A small program waits until one of the `sleep` is stopped (`proc_pidinfo`), sends
  the daemon SIGSTOP, and SIGCONT 4 seconds later. The next job looks whether MARKS still grows. Only with a `QRUN_HOME` of its own.
- An idea, not tried: `still_there` calls `end` again in its half second and does not only look. `2026-12-29-a-job-held-in-its-start-blocks-the-next-daemon.md` needs the same for the jobs with `hold`.
- What such a chain does in a process group of its own, which no line names: `2026-12-29-what-the-last-look-at-a-job-could-not-reach-is-not-named.md`.
- [What a job leaves running](../../docs/features/daemon.md#what-a-job-leaves-running).
- A second `end` finds only the job's own group: without `hold`, what a process outside it was found by is gone by then. Such a group is the other ticket's.

## Log

- 2026-12-30: filed from `2026-12-29-four-unit-tests-fail-on-a-busy-mac.md`.
