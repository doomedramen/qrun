---
title: Find out why a_job_does_not_go_on_while_it_is_ended can say "not started"
status: done
milestone: 3. Released
priority: P2
area: tests
created: 2026-12-28
raised-by: agent
owner: loop-implementer
branch: 2026-12-28-a-test-gives-up-before-its-job-has-started
rejections: 0
---

## Problem

In a run of the whole suite on macOS, one of 257 tests in `tests/integration.rs` failed in its preparation:

```
$ scripts/q run -g heavy -- gtimeout 600 cargo test
thread '<unnamed>' panicked at tests/integration.rs:3813:17:
not started
test result: FAILED. 256 passed; 1 failed; ... finished in 79.51s
```

`a_job_does_not_go_on_while_it_is_ended` starts several daemons at once and gives each job 10 seconds until its `sleep` processes are seen. The cause is not known: a busy machine,
or a job that was really late or had another number of `sleep` processes than expected. The message does not tell these apart. The branch it ran on changed only docs and one line of another test.

## Acceptance criteria

- [ ] The cause is named with evidence. If it is a fault of qrun, it is fixed with a test that failed before.
- [x] If the machine was only busy, the test no longer depends on its speed, and a failure in the preparation says how many processes it saw.

## Log

- 2026-12-28: filed by the implementer of `2026-12-26-readme-for-a-newcomer.md`.
- 2026-12-29 (orchestrator): the cause of the first failure stays unknown after 89 rounds without it. That is accepted if the review agrees with what is ruled out: the next failure says what it saw.
- 2026-12-29 (implementer): what macOS had logged during the two failed runs (`log show`, `launchd` and `XprotectService`), with the label of each daemon
  matched to its test by the hash of its directory, and what was tried. No test failed by a fault of qrun that could be found.
  - **`a_command_that_begins_with_a_dash_is_a_command`** (run of 2026-12-29, "still running after 120s"). `run` waited rightly: its job had not ended.
    - macOS scans a new program at its first start and holds the start until that is done. The test wrote a new program for each name. The hung `run`
      began at 01:07:49.4. At 01:07:49.602 a scan began that lasted 137.2 s; the test gave up at 01:09:49.4. Of 92 scans in that window only one other took more than 15 s.
      The log does not name the scanned file, so that this scan was the one of `+x` is very likely, not proven.
    - Provoked without load: the old test with a program of 1 GB (its scan takes seconds) and a limit of 2 s fails in the same way, `these run:
      /bin/sh .../-c -a b c`, and `run` has printed only `queued task 1`. The new test passes with the same program and limit.
      `cancel` ended such a held job in 0.3 s.
    - Ruled out: the daemon was one and the same process from 01:07:45 to the end, and ended at once on SIGTERM, so it was neither lost nor hung nor started again; no
      crash report of qrun or a shell from that time. What `run` asks the daemon has a limit for each answer.
    - Now: one program with three links, started once by the test before the limit counts.
  - **`a_daemon_whose_directory_was_moved_does_not_end_under_its_job`** (the same run). Its daemon may be idle for 500 ms, and launchd logged a second one at
    01:07:59.999, started by the `submit` that came later than that. A test at fault. Now the `submit` starts the first daemon itself, which cannot end before it has the job, and the job
    ends when the test says so, not after 4 s.
  - **The replaced program** (same run) explains neither. A `run` that waits goes on when its program is replaced (16 of 16, by rename and by link). Replaced every 0.3 s during the
    second test, 11 of 72 rounds failed, each within 11 s and never by hanging: the program was not found, or killed by signal 9 before it printed, or (once) no daemon came up in time and `run` said so with exit 2. Hence the new line in `.loop/local.md`.
  - **`a_job_does_not_go_on_while_it_is_ended`** (run of 2026-12-28, this ticket): the cause is not known. Known is:
    - It was not a slow machine. Of its 12 jobs, 11 had all their `sleep` and were being ended 0.5 to 1.3 s after their daemons had started. Only one
      (`hup2-KILL`) did not get there in 10 s, though its shell had already noted a line.
    - Not a replaced program: that branch had changed nothing in `src/`. Not a scan either, as far as one can tell: its job starts only programs of the system. The daemon was not lost:
      one process until the test ended it. No crash report of a shell from that time.
    - Not seen again: 0 of 89 rounds alone, some at a load of 23. `ps` gave a group in 3000 of 3000 tries.
    - One way that fits, not shown: if the shell cannot start `ps`, it notes an empty line, and the test then looks for a group without a number. That fails at once now and says so.
    - The next failure explains itself: number of `sleep`, state and output of the task, and its processes. A `run` that takes too long shows what it has printed and which jobs run.
  - The ticket on the two Mac tests (`2026-12-29-two-mac-tests-fail-under-load.md`, on another branch) has other causes than this one. Both of its criteria are met here.
  - **Checks**: Linux, full suite: 269 integration tests passed, none failed (before the line for git below). Clippy and `cargo fmt --check` are clean. On the Mac the first full run was killed after 54 s.
    The `a_job_` tests, ten rounds in a job: nine passed, one was hung up in the same way. The cause is in the tests: `git commit` left its upkeep process behind while another test kept something
    stopped, and macOS then sends SIGHUP to the whole job. The `git` helper now sets `maintenance.auto=false`. Numbers, and what is left open for the first run:
    `tickets/open/2026-12-29-a-queued-suite-was-killed-and-nobody-knows-by-whom.md`. It does not explain the failure of this ticket: there only one job stood still, and the suite went on.
  - Mac, full suite once more, with the line for git: exit 0, 264 integration tests passed, none failed (task 1313, 1m52s).
- 2026-12-29: review: approve with changes. It repeated the hang-up of a whole job with a daemon of its own: 12 of 13 jobs with something stopped, 0 of 13 with nothing stopped, 0 of 10 with the daemon in a
  session of its own. It also found that a command waits for the lock without a limit and without a word.
- 2026-12-29 (implementer): the points of the review.
  - The ticket on the killed run is P3 now, with a title, problem and criteria that fit what is known: `tickets/open/2026-12-29-a-queued-suite-was-killed-and-nobody-knows-by-whom.md`.
    `docs/features/run.md` names the system among those that can have killed a job.
  - New ticket: `tickets/open/2026-12-29-a-command-waits-for-the-lock-without-a-word.md`.
  - `job X has not started` now also prints state, times, result and output of each task, and the processes of the test. Both messages were provoked and read.
  - One cause of the first failure (`a_job_does_not_go_on_while_it_is_ended`) is not ruled out: this one job may have ended early, because its state was not recorded then. The next failure will show it.
- 2026-12-29 (merger): merged and closed. The tests wait for the system's scan of a new program and say what they saw; the `git` helper leaves no process behind that gets a job hung up; `docs/features/run.md` names the scan and the hang-up. Review: approve with changes, changes made. After the rebase, on macOS and on Linux (OrbStack): `cargo build` (macOS), `cargo clippy --all-targets -- -D warnings` and `scripts/q run -g heavy -- ... cargo test` passed: macOS 264 integration tests, task 1325; Linux 269, task 1324; no failures. `cargo fmt --check` clean. The first criterion stays unticked: accepted by the orchestrator and the review.
