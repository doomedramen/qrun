---
title: Make four unit tests about ending jobs hold on a busy Mac
status: in-progress
milestone: 3. Released
priority: P2
area: daemon
created: 2026-12-29
raised-by: agent
owner: loop-implementer
branch: 2026-12-29-four-unit-tests-fail-on-a-busy-mac
rejections: 0
---

## Problem

On a Mac with many other processes at work, these unit tests fail now and then, and with them the whole suite:

- `what_hangs_while_it_ends_is_waited_for_in_all_of_the_time` (`src/jobs.rs`): what the second job has left still lives after `end_left`.
- `a_job_that_cannot_be_ended_leaves_the_others_their_time`, `a_job_that_hangs_leaves_the_others_their_time` (`src/jobs.rs`).
- `a_chain_of_processes_is_ended_though_each_one_found_is_gone` (`src/tree.rs`): `end_rest` returns a process that still runs after its 3 seconds.

Measured on 2026-12-29 (macOS, load average from 118 down to 27): the unit tests 12 times each with the sources of `main` and of the branch
2026-12-29-hidden-proc-lets-a-cancelled-job-go-on, in turn, nothing else in the queue group. At least one of the four failed in 5 of 12 rounds with `main` and in 6 of 12 with the branch.
No other test failed. The suite of that branch had failed by two of them before (log of its ticket).

**Load on the processors alone does not cause it**: 14 rounds at a load average of 70 to 174, no failure (the second review of that ticket).

A plausible cause, not shown: the list of the processes was slow. All four work against limits of 3 to 6 seconds and call `tree::all` or `tree::look`, and on macOS
these could wait for a program that is slow to start. 2026-12-29-a-slow-start-of-any-program-silences-the-daemon has mended that since. The numbers above are from before it,
so measure again first.

They run with real time limits (`END_LIMIT`, 3 seconds). Not looked into: whether only the tests are too strict, or a job can also be left alive by qrun itself on such
a machine.

## Acceptance criteria

- [ ] Measured again with the mend of 2026-12-29-a-slow-start-of-any-program-silences-the-daemon. If nothing fails any more, also while programs are slow to
      start, the log says so and the ticket is closed.
- [ ] The log says for each test why it fails under load, and whether qrun itself can leave a process of a job alive there. If it can, that has a fix or a ticket.
- [ ] The four tests do not depend on how busy the machine is. Shown by repeating them under load, with the number of rounds.
- [ ] Each still fails without the behaviour that it is for.

## Log

- 2026-12-30, tune-up: 15 of the 48 full suites on the Mac on 2026-12-29 had a failing test or ran out of time, 64 of 160 minutes; two of these four tests failed one of them (14:04 UTC, branch `2026-12-29-hidden-proc-lets-a-cancelled-job-go-on`). At least four
  failures of this kind led to real faults of qrun, so the second criterion matters most ([finding](../../docs/research/2026-12-30-tune-up.md)).
