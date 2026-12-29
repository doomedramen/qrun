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

Not known, and to be looked at first:

- whether somebody ended it from outside qrun, with `kill` or `pkill`. Another suite with the same command line, `gtimeout 600 cargo test`, had ended in another worktree 54 s before, so a
  `pkill -f` meant for that one would have hit this one;
- whether something sent a signal to a number that had been given out again. The two suites used so many numbers that these started again from the beginning about once a minute.

## Acceptance criteria

- [ ] It is known who sent the signal, or it is shown that no process of qrun and no test can have done it.
- [ ] If qrun did it, it is fixed with a test that failed before. If a test did it, that test signals only what it has started itself.

## Log

- 2026-12-29: raised in the work on `2026-12-28-a-test-gives-up-before-its-job-has-started.md`.
