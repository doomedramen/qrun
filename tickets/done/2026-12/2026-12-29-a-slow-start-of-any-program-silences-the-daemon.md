---
title: Keep the daemon answering on macOS while some other program is slow to start
status: done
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

- [x] The daemon answers within its usual time while another program is held up in its start, shown with a stand-in for the slow call or a real one.
- [x] The list of processes is as complete as before for what it is used for (which processes belong to a job), also for processes that begin or end while it is made, and for processes of other users.
- [x] No line in the log says that the next job runs beside something when that is not known.
- [x] Nothing on Linux changes.
- [x] A test fails without the change and does not depend on load.

## Notes

- Smallest fix the hunter saw, not tried: build the list from `proc_listpids` and `proc_pidinfo`, which answered during the block.
- `docs/decisions/2026-12-24-which-processes-belong-to-a-job.md`.

## Log

- 2026-12-29: filed from the bug hunt and claimed by the orchestrator.
- 2026-12-29, implementer:
  - **Cause, now shown and not concluded.** `sysctl` (`KERN_PROC_ALL`, and `KERN_PROC_PID` for that process) waits for each process in the middle of a
    `posix_spawn`. Reproduced at will: a program for which the system opens a FIFO that nobody writes to. A watcher saw it five times in 15 minutes on its own as well
    (0.3 to 0.8 s, `analyticsagent`, `suggestd` and others). `proc_listpids`, `proc_pidinfo` (short info, unique number, coalition), `getsid` and `kill` with signal 0 were asked
    68 times for the processes that could not be read: never more than 0.03 s.
  - **Changed**: `src/tree.rs` for macOS makes the list, the look at one process and at a group from these calls, and knows a process by its unique number, not its start.
    `src/jobs.rs`: `sysctl` only for the start of another user's process, with a limit; one more look before the log says that the next job runs beside something.
    Signals to a process in the middle of its start block too (found on the way), so each one has a limit. [Decision](../../docs/decisions/2026-12-29-the-list-of-processes-on-macos-waits-for-none-of-them.md).
  - **Old and new list side by side** (the old `sysctl` list before and after each new one, 60 s, while seven loops start, `exec`, stop and end processes, one of 200 MB,
    and with zombies): 1,502 rounds, 1,274,337 entries that both old lists had alike, 13,501 of them zombies. Missing in the new one: 0. Parent and group differed: 0. State
    differed: 150, all of them children of the loop that stops and continues its child all the time. The unique number changed for a living process: 0. Only in the new one: 920, which
    started after the first list and were gone before the last. An earlier run of 1,956 rounds: 0 missing. With a C program that does the same, 100 and 800 rounds, of
    81,306 and 669,166 entries 11,767 and 93,752 were root's: 0 missing. A process of 1.5 GB that is ending, and then a zombie, is told alike by both at each moment.
  - **By hand** with a real start that is held up for 3 s: `qrun run` of a job with a rest 0.7 s (before: 2.6), `cancel` 0.3 s (before: 2.9). The job's own program held up for 7 s:
    `cancel` 3.8 s, a job that leaves it 3.8 s after its end; no line in the log, nothing left.
  - **Without the change** the new tests fail: `cargo test --lib -- slow_to_start what_was_ended_at` with the old list, signals without a limit and no second look: 3 of 3 failed.
  - Other calls that can block like this: none found in the daemon. It reads no arguments and no environment of a process, does not call `launchctl` (only commands do), and starts
    nothing but `sh`. pueue asks `proc_pidinfo` and sends signals; the latter can wait for a job's own program (see the decision).
  - **Checks**: `cargo clippy --all-targets -- -D warnings` clean on both systems, `cargo test --lib` on Linux: 142 passed (before the last change, which touches macOS only: a
    signal is sent without a limit if the system has no thread left).
  - The first full suite on macOS: 271 of 273 integration tests passed. `a_job_keeps_its_project_when_the_folder_is_gone` and `no_code_in_a_name_or_a_command_reaches_the_terminal`
    failed. Both race with the start of their own job, which this change does not touch. The first is mended here with a commit from
    `2026-12-29-daemon-of-a-system-service-dies-with-it`, the second on `2026-12-29-a-script-on-standard-input-never-runs`.
  - The hunter's random trial (seed 9101, 240 s, 15 callers, profile `all`): 859 jobs, 1,685 calls, 61 daemons ended. `check.py` found no fault, nothing was left, and the daemon's log
    has no line that something could not be ended.
  - The second full suite, with the last code: 272 of 273 integration tests passed, `no_code_in_a_name_or_a_command_reaches_the_terminal` failed again. The same test, eight copies at once,
    three times, passed 1 of 24 on this branch (twice), and 1 of 24 on each of two other branches without this change: it is the load (about 280 then). Alone it passed 6 of 6.
    cargo stops at the first test file that fails, so the three after it ran by themselves:
    `scripts/q run -g qrun-mac -- cargo test --test licences --test q --test release`, all passed.
- 2026-12-29, implementer, after the review (approve with changes):
  - "Nothing on Linux changes" is not literally true. One thing does: when something of a finished job is not gone after the 3 seconds, qrun looks again for up to 0.5 seconds before
    it writes the line, there too, and the daemon answers that much later. If nothing stays, nothing changes.
  - The start of a new daemon after one that died wrote the line without that second look (`Left::end_jobs`; the reviewer saw it false in 7 of 8 rounds with a leftover held in its start,
    and in 0 of 5 with his patch). It looks again now. Test: `the_next_daemon_looks_again_too`.
  - Measured by the reviewer: the random trial, 965 jobs and 62 daemon kills, without a fault. With another program held for 4 s, `run` 0.55 s (before: 3.7) and `cancel` 0.3 s
    (before: 4.0). With the job's own program held for 12 s, `cancel` 3.7 s (before: 11.4). Old against new list: 300 rounds, 279,211 entries, no difference.
  - Filed: `2026-12-29-a-job-held-in-its-start-blocks-the-next-daemon.md`, `2026-12-29-pueues-kill-of-a-group-has-no-time-limit.md`.
- 2026-12-29, implementer, after 20 rounds of the unit tests on the merge stack:
  - `what_was_ended_at_the_last_moment_is_not_said_to_stay` failed once in 20: the second look took a process that is ending for gone, although it can hold its files, such as a port, for some
    milliseconds more. That was a fault of the program too: the next job could start in that moment. The second look now waits for it, for the same half second, and does not name it.
    Test: `what_is_ending_at_the_last_moment_is_waited_for`.
  - `SlowStart` closes the files that it got from the test process: it kept the pipes of other tests open.
- 2026-12-29, implementer: `docs/features/daemon.md` now says exactly which process that is still ending is waited for in the half second, and which is named. No code changed.
- 2026-12-29, closed by the merger: the list of processes on macOS waits for none of them. Review: approved with changes, made. On top of the stack of seven branches: `cargo build`, `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check` exit 0; `gtimeout 600 cargo test --no-fail-fast` on macOS 465 passed, 0 failed (task 1424); `timeout 600 cargo test --no-fail-fast` on Linux 467 passed, 0 failed, clippy exit 0 (task 1423).
