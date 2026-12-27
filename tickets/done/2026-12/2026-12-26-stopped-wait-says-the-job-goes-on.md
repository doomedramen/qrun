---
title: Let a stopped `run` or `wait` say that its job goes on
status: done
milestone: 3. Released
priority: P2
area: cli
created: 2026-12-26
raised-by: human
owner: loop-implementer
branch: 2026-12-26-stopped-wait-says-the-job-goes-on
rejections: 0
---

## Problem

An agent stopped its call, took the job for ended, and the job held its group for 33 minutes. A `run` or `wait` that is stopped ends
without a word, although the job goes on (`docs/features/run.md`, "Errors"). The human chose on 2026-12-26 that it says so
(`docs/decisions/2026-12-26-answers-to-the-review-pack-of-milestone-2.md`).

## Acceptance criteria

- [x] On TERM, INT and HUP, `run` and `wait` print one line on stderr:
      `qrun: stopped waiting; task 12 goes on: qrun wait 12 prints its result, qrun cancel 12 ends it`
- [x] They then end by the same signal, so that a shell still sees 143, 130 or 129. The job is not touched.
- [x] A signal that was ignored when `qrun` started (`nohup`) stays ignored.
- [x] Writing the line cannot keep the process alive: with a full pipe that nobody reads, it still ends at once.
- [x] Before there is a task to name, a signal ends the command as it does today, without the line.
- [x] A `run` or `wait` that is not stopped prints nothing more than before.
- [x] `docs/features/run.md` and `docs/features/submit-wait.md` describe it, and name a test for each statement. The tests of the
      signals fail on the commit before the change.

## Notes

- `docs/research/2026-12-25-a-job-nobody-waits-for.md`, "Option 2 in detail": tried there with a script around `qrun run`, not
  built. KILL cannot be caught. If the job ends in the same moment, the line is still right, because `qrun wait 12` has the result.
- `docs/knowledge.md`, "Tell an agent, or a person, what they cannot see".
- `2026-12-24-gemini-cli-wait-and-status.md` changes the same loop, `wait_for` in `src/cmd.rs`.

## Log

- 2026-12-26: filed from the human's yes to the ideas in the review pack of milestone 2.
- 2026-12-27 (implementer): done. New `src/stopped.rs`: a `Line` that lives from the moment `run` or `wait` knows its task until the
  result is about to be printed. Meanwhile TERM, INT and HUP have a handler that writes a line made before, and ends the process by the
  same signal. `run` and `wait_for` in `src/cmd.rs` make it and drop it. `stderr_unless_blocked` cannot be called in a handler (it takes a
  lock of the standard library), so its question to `poll` is now `out::stderr_takes_now`, which both use.
  - Decided ([record](../../docs/decisions/2026-12-27-when-a-stopped-wait-says-that-its-job-goes-on.md)): no line while the result is
    printed; as process 1 of a container all is as before, because there a handler would end a command, and its job, that such a signal
    does not end today.
  - Not covered, and said in `run.md`: in a container or sandbox that ends with the command although `run` is not process 1, the job ends
    too, and the line is wrong.
  - The tests on the code of `main` (`e2c1c0c`), `scripts/q run -g heavy -- sh new.sh`, task 888, a script that ran the new tests with
    both programs: `a_stopped_run_or_wait_says_that_its_job_goes_on` and `a_run_that_is_blocked_is_stopped_at_once` failed there and
    pass here. The other new ones pass on both, as they should: they show what must not change. (In that run
    `the_daemon_and_the_jobs_of_a_waiting_run_are_stopped_as_usual` failed on both, by a fault in the test, which is mended.)
  - Without the exception for process 1, `a_run_that_is_process_1_is_not_stopped` fails on Linux with exit 129 (task 889).
  - By hand on macOS, in a `QRUN_HOME` of its own: `gtimeout -s TERM|INT|HUP 0.5 qrun wait 0` prints the line; `wait` of bash
    gives 143 after a TERM; `gtimeout 0.3 qrun run -- sleep 45`, which sends its signal twice, had the line 40 times out of 40.
  - Checks: `scripts/q run -g heavy -- cargo test` on macOS, task 891, exit 0 (121 + 5 + 240 + 3 + 4 passed); after it only this log and
    one sentence under "Not tested" in `run.md` changed. `cargo clippy --all-targets -- -D warnings` and `cargo test` on Linux
    (`qrun-linux`), task 895, exit 0 (120 + 5 + 241 + 3 + 4 passed). `cargo build`, `cargo clippy --all-targets -- -D warnings` and
    `cargo fmt --check` on macOS, exit 0. Two runs before these (tasks 889, 890) failed in `every_feature_doc_names_tests_that_exist`
    only, because `run.md` named a test under the wrong file, and task 892 on Linux because its copy of `run.md` was still the old one.
- 2026-12-27 (implementer): after the review, `run.md` and the decision record say that of two different signals in the same moment either
  can end `run` (seen by the reviewer in 23 of 48 runs on macOS and 24 of 48 on Linux, each with the line once); "changes nothing" was wrong.
  The comments in `src/stopped.rs` did not say it. `scripts/q run -g heavy -- cargo test --test docs`: exit 0.
- 2026-12-27 (merger): merged and closed. A stopped `run` or `wait` now says on stderr that its job goes on. Review: approved, the change
  it asked for is made. Checks on the rebased branch: `cargo build`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check` and
  `cargo test --no-run`, each exit 0; `scripts/q run -g heavy -- cargo test` on macOS, task 904, exit 0; clippy and `cargo test` on Linux
  (`qrun-linux`), task 905, exit 0.
