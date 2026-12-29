---
title: Find out who killed a queued test run on the Mac
status: open
milestone: 3. Released
priority: P1
area: daemon
created: 2026-12-29
raised-by: agent
owner: unassigned
branch:
rejections: 0
---

## Problem

`scripts/q run -g heavy -- gtimeout 600 cargo test`, from the worktree of `2026-12-28-a-test-gives-up-before-its-job-has-started`:

```
qrun: task 1299 killed (exit 137), waited 1h33m23s, ran 54s
```

Every test that had ended was ok. The agent that queued it ended nothing. A job that is killed without a reason is a lost job, so this is P1 until it is known whether qrun did it.

What is known, from macOS's own log (`log show`), the log of the daemon and the folders of the interrupted tests:

- `cargo` and the test program ended within 3 ms of each other, at 04:24:11.516 to 04:24:11.519. So the signal went to the whole group, or to `gtimeout`,
  which passes SIGTERM, SIGINT and SIGHUP on to its group. Which signal it was is not known: the result is 137 for all of them.
- The shared daemon did not end or start again: it noted the result and started the next job in the same second.
- No `qrun cancel`: from 04:23:50 on every `qrun` process that macOS logged was one of the suite's own. (Commands of other worktrees do show in that log two minutes earlier.)
- No crash report and no report of low memory from that time.
- Running at that moment were the tests with the folders `killed`, `other`, `wait`, `watch`, `watchend`, `watchfit`, `watchlast`, `watchsil`; `watchnod` and `projonce` had just begun.

Found since (see the log): macOS sends such a signal, SIGHUP, to a whole job when a `git commit` in it leaves its upkeep process behind while something in the same process group is stopped.
The tests did both. For this run it is very likely and not proven: the last file of the interrupted `projonce` was written by its `git commit` at 04:24:11.515, 1 to 4 ms before the end, but which process was stopped then is not known.

## Acceptance criteria

- [ ] It is known who sent the signal, or it is shown that no process of qrun and no test can have done it.
- [x] If qrun did it, it is fixed with a test that failed before. If a test did it, that test signals only what it has started itself.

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
