---
title: On macOS a job with something stopped in it can be hung up by the system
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

On macOS a job can be killed though nobody ended it. If something in it is stopped (SIGSTOP) when a process of the job ends, or leaves with `setsid`, whose parent has already ended, macOS takes the
job's process group for orphaned and sends SIGHUP to all of it. `git commit` can leave such a process behind, for its upkeep. qrun then says `killed (exit 137)`, as for every signal.

It happens only in jobs: the daemon runs in the session of launchd, so launchd counts as a parent from the same session. From a shell it was never seen.

| what ran | jobs or rounds killed |
|---|---|
| a process whose parent has ended ends or calls `setsid`, beside a stopped one | 10 of 10 |
| the same with nothing stopped | 0 of 10 |
| three `git commit` beside a stopped process | 18 of 40 |
| the same with nothing stopped, or with `maintenance.auto=false` | 0 of 40 each |
| the review, with a daemon of its own: something stopped in the job | 12 of 13 |
| the review: nothing stopped | 0 of 13 |
| the review: the daemon in a session of its own | 0 of 10 |

A daemon in a session of its own on macOS would end this: 0 of 10 instead of 10 of 10.

Our own tests met it: one round of them certainly, and very likely the full run of task 1299 (killed after 54 s). They no longer leave such a process behind. `docs/features/run.md` names this way to be
killed. P3 because a job seldom has something stopped in it.

## Acceptance criteria

- [ ] It is decided, with a record in `docs/decisions/`, whether the daemon gets a session of its own on macOS or this stays as documented. The record answers:
  - what launchd does with it. The daemon leads its process group when launchd starts it, so it cannot call `setsid` itself; it would have to start a second process, while launchd and `src/launch.rs` know
    the daemon by the number of the first;
  - what becomes of `docs/decisions/2026-12-25-a-job-is-ended-from-the-outside-in.md`, whose order of ending a job is there because of this signal, and of a daemon of an older qrun beside a new command.
- [ ] If the daemon gets one, a test on macOS shows a job that goes on in the first case of the table and fails without the change, and the sentence in `docs/features/run.md` goes.

## Log

- 2026-12-29: raised in the work on `2026-12-28-a-test-gives-up-before-its-job-has-started.md`.
- 2026-12-29: it happened again, to 1 of 10 rounds of the `a_job_` tests in a job: `gtimeout` ended by SIGHUP between 04:28:17.186 and .215, with a `git commit` of a test at .208 and,
  very likely, a `qrun` that the `late` tests keep stopped. Tried in jobs of a daemon of its own:
  - three commits beside a stopped process: 18 of 40 rounds hung up; beside one that only sleeps 0 of 40; with `maintenance.auto=false` 0 of 40;
  - a process whose parent has ended, and that ends or calls `setsid`, beside a stopped one: 10 of 10; every other order, or nothing stopped: 0 of 10;
  - the same from a shell and not from a job: never. The daemon runs in the session of launchd, as `docs/decisions/2026-12-25-a-job-is-ended-from-the-outside-in.md` says;
  - the tests with `project` in their name, beside a stopped process: 8 of 12 rounds hung up. With `maintenance.auto=false` in the `git` helper of `tests/integration.rs`: 0 of 12. That is the repair, on the same branch.
- 2026-12-29: left open for whoever triages it: the first criterion for the first run, and whether `docs/features/run.md` should say that a user's own job can be hung up this way on macOS
  (a commit while something in the job is stopped). No signal of qrun is part of it.
- 2026-12-29: the review of `2026-12-28-a-test-gives-up-before-its-job-has-started.md` repeated it (the last three rows of the table). P1 to P3, title, problem and criteria changed to what is known now.
  About task 1299 stays known: no `qrun cancel`, no restart of the daemon, no crash report; the last file of a test was written by its `git commit` 1 to 4 ms before the end. Which process was stopped is not known.
