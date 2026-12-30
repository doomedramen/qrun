---
title: Make four unit tests about ending jobs hold on a busy Mac
status: done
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

- [x] Measured again with the mend of 2026-12-29-a-slow-start-of-any-program-silences-the-daemon. If nothing fails any more, also while programs are slow to
      start, the log says so and the ticket is closed.
- [x] The log says for each test why it fails under load, and whether qrun itself can leave a process of a job alive there. If it can, that has a fix or a ticket.
- [x] The four tests do not depend on how busy the machine is. Shown by repeating them under load, with the number of rounds.
- [x] Each still fails without the behaviour that it is for.

## Log

- 2026-12-30, tune-up: 15 of the 48 full suites on the Mac on 2026-12-29 had a failing test or ran out of time, 64 of 160 minutes; two of these four tests failed one of them (14:04 UTC, branch `2026-12-29-hidden-proc-lets-a-cancelled-job-go-on`). At least four
  failures of this kind led to real faults of qrun, so the second criterion matters most ([finding](../../docs/research/2026-12-30-tune-up.md)).
- 2026-12-30, implementer: **nothing fails any more, so no test and no code was changed.** "The four tests" below is the built test program of `cargo test --lib` with the names of the four; one round is one run of all
  four at once, about 6.1 s.
  - **Today's `main` (63b5689), macOS: 162 rounds, 0 failures.** The load average is that of the machine, most of it from others:

    | Rounds | Beside them | Load average | Failed |
    |---|---|---|---|
    | 42 | nothing of our own | 32 to 93 | 0 |
    | 48 | a program of our own held in its start for 8 s at a time; in 40 of them a second one for 0.5 s at a time | 52 to 104 | 0 |
    | 36 | 8 busy processes for 60 s (task 1801, ran 1m00s) | 15 to 23 | 0 |
    | 36 | 8 busy processes for 60 s, and a program held for 8 s at a time (task 1804, ran 1m00s) | 15 to 26 | 0 |

    Linux (`qrun-linux`, load average 1 to 3, no load of our own): 25 rounds, 0 failures (task 1806, ran 2m31s).
  - **The cause is shown.** The same tests from d086250, the commit before the list of processes was changed: 3 rounds without a held program, 0 failures. With one held for 8 s at a time, 6 of 6 rounds failed, at a load
    average of 35 to 50, with the failures of the ticket. A program is held in its start by `posix_spawn` with a FIFO that nobody writes to, as `SlowStart` in `src/jobs.rs` does it.
  - **Why each one failed**: one list of the processes took longer than all the time that the test gives.
    - `what_hangs_while_it_ends_is_waited_for_in_all_of_the_time` (4 of the 6 rounds): the 3 seconds were over with the first list, and what the second job had left still lived.
    - `a_job_that_cannot_be_ended_leaves_the_others_their_time` (5 of 6): the same with the second of two jobs after a crash.
    - `a_job_that_hangs_leaves_the_others_their_time` (6 of 6): the same; `settle` said that the second job cannot be ended.
    - `a_chain_of_processes_is_ended_though_each_one_found_is_gone` (5 of 6): `end_rest` had time for one look, and returned a process that still ran.

    It was a real fault of qrun, not of the tests: the daemon was as slow (`2026-12-29-a-slow-start-of-any-program-silences-the-daemon`, which mended it).
  - **Can qrun itself leave a process of a job alive on such a machine?** Not seen from load or slow starts. Trial with the built `qrun` of `main` and a daemon of its own: a job that leaves a process in its group, one in a
    group of its own, and in each of these two groups a chain in which each process starts the next one and ends. The next job of the group looks what still lives. With 8 busy processes and a program held in its start:
    16 jobs that ended and 12 that were cancelled, nothing left (task 1805, ran 1m00s).
    **By the code it can, if the 3 seconds go by while the daemon does not run**: the limit is one of the clock, so after that there is only one more look and one more signal. Forced with SIGSTOP to the daemon for 4 s
    in the middle of the ending: in 5 of 24 rounds a chain went on beside the next job. Each time the log named the job's own group; in one of the 5 a chain in another group went on as well, unnamed. The other processes of the
    job were always ended. The same with SIGSTOP to `cancel`: 25 rounds, nothing left. Filed: `2026-12-30-what-a-job-leaves-gets-one-signal-when-the-time-is-up.md`; the unnamed group is that of
    `2026-12-29-what-the-last-look-at-a-job-could-not-reach-is-not-named.md`, which has the number now.
  - **Third criterion, its limit**: the tests still have real time limits of 3 and 6 seconds. A machine that does not let the test program run for that long would fail them. None of the rounds above came near it: the longest took 9.2 s,
    with its start, the others 6.0 to 6.5 s.
  - **Each still fails without its behaviour**, 3 of 3 rounds each, on a copy of the sources:
    - `share` gives the first job all of the time: `a_job_that_cannot_be_ended_...` and `a_job_that_hangs_...` fail.
    - `end_all` goes through the jobs once only: `what_hangs_...` and `a_job_that_hangs_...` fail.
    - `stop` takes one that is gone for nothing new, and no group gets a signal as a whole (as before 2026-12-25): `a_chain_...` fails. Without the first of the two only, it passes on macOS: the signal to the group is enough there.
  - **Checks**: only tickets changed, so the full suite was not run. `cargo test --test docs`: 5 passed (0.8 s).
- 2026-12-30, implementer, after the merger found a changed `src/tree.rs` in the main checkout: **that was my mistake, and the results above hold.** My script for the third change (`share`, `end_all` and `stop` are the three) failed at
  its first try to load its first lines, so it did not go to the copy: its `gsed` changed `src/tree.rs` in the main checkout, uncommitted, from about 16:40 to 16:55 UTC. It built nothing in that try. The merger restored the file.
  - The second try ran in the copy: it began by putting back the whole file, and the change in the main checkout was still there afterwards. All results of "Each still fails without its behaviour" are from programs built
    in the copy, whose unchanged files are those of 63b5689 (compared), so nothing was repeated.
  - The 162 rounds on macOS used one test program, built in this branch's worktree before any change was made, and Linux the sources of the commit. The trial used the `qrun` of `main` built at 16:20 UTC. The next build of that one is from 16:55:36,
    after the file was restored at 16:55:21.
- 2026-12-30, merger: closed. Review approved. Only tickets changed: nothing failed any more, so no test and no code was changed. The full suites of this stack on both systems ran on its top; numbers in the log of 2026-12-30-a-red-ci-on-main-means-a-fault.
