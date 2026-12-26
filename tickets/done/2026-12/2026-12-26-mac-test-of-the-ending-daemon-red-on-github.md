---
title: Find out why the test of a daemon that ends itself is red on GitHub's Mac
status: done
milestone: 2. Hardened
priority: P1
area: daemon
created: 2026-12-26
raised-by: agent
owner: loop-implementer
branch: 2026-12-26-mac-test-of-the-ending-daemon-red-on-github
rejections: 0
---

## Problem

The last two finished runs of the CI on `main` are red on macOS, both in
`no_job_is_lost_or_run_twice_when_the_daemon_ends_itself` (`tests/integration.rs`). Linux is green in both. "CI is green" is a
"Done when" of milestone 2.

- Run 51943816030 (8994bd0): `1 hits, 13 daemons`. The test wants 4 hits and 8 daemons. 219 passed, 1 failed.
- Run 51952484408 (fe3c68e): in four of the eight workers `still running after 120s: wait N`. The jobs only `echo` a line into a
  file. 221 passed, 2 failed.

It is not known whether the test or the program is at fault. For the program: a `wait` that does not end, or a job that does not
start, would be a lost job (`docs/goals.md`, "Must never happen"). For the test: GitHub's Mac may just be slow. The rounds have a
deadline of 6 seconds, but in the green runs before (51927575890, 51938456319) the test took more than 60 seconds there as well.
So something takes very long even when it passes. Not looked into: launchd may hold back a service that is started again soon after
its end, and this test ends daemons all the time.

The other test that failed in run 51952484408 is `a_result_that_could_not_even_be_noted_is_unknown`: its `remove_dir_all` of `jobs/`
got `Directory not empty`. A likely reason, by reading only: the daemon wrote a file there at that moment. Then the test is at fault.

## Acceptance criteria

- [x] The log says what takes the time in the first test on GitHub's Mac, with evidence, and whether the program or the test is at
      fault.
- [x] If it is the program, it is repaired, with a test that failed before. If it is the test, it still fails for a daemon that ends
      under its jobs, and does not depend on how fast the machine is.
- [x] The second test no longer fails when something writes into `jobs/` while the folder is removed.
- [x] A run of the CI on `main` after the merge is green in all four jobs. The log names it.

## Notes

- `gh run view 51952484408 --log-failed`.
- The runs 51811827123 and 51882396313 are red for another reason: `The job was not acquired by Runner`. They ran no test on macOS.

## Log

- 2026-12-26: filed while the review pack of milestone 2 was built.
- 2026-12-26: **What took the time.** Run 51954629738 on GitHub, on a temporary branch (the human allowed it), with a trace of every
  step of the commands and the daemon, and this test alone, twice. The first time single `wait`s took 22, 32 and 66 seconds, the
  second time none did. In the 66 seconds two `wait`s for jobs that were done started 42 daemons, one after the other. Each time:
  1. The `wait` finds no daemon, starts one, gets its answer, gives back the lock and pauses for 20 ms.
  2. The daemon has nothing to do and ends itself after the 200 ms that the test gives it.
  3. The `wait` looks at its task only now. In all 71 such cases this was 251 to 348 ms after the answer. So it starts the next one.

  A start takes about 1.4 s, of which launchd holds back `kickstart` for 1.0 s (`ThrottleInterval` 1, longest seen 1.07 s). It is not
  10 s, and no start failed.
- 2026-12-26: **Whose fault.** Both. No job was lost: each result was in the queue file, and `ran` was right in the end. But nothing in
  the program limited how often a `wait` could miss its look. With the 10 minutes that users have, it cannot happen in practice. The
  test asked for 4 hits in a fixed time. Neither change named as a suspect is the cause: the green runs before took 131 and 147 s in
  this test, and the time was only never limited. 2026-12-24-tests-for-the-daemon gave commands their 120 s, and so the second red run
  shows as `still running`. That the two red runs had this cause is inferred from the same picture, as they had no trace.
- 2026-12-26: **Program.** `wait_for` (`src/cmd.rs`) looks at the task with the lock held after it had to start the daemon, so that one
  cannot end itself before. New test `a_slow_wait_does_not_start_one_daemon_after_the_other`, which stops the `wait` for 100 of every
  110 ms: without the repair 4 of 4 failed (`5 daemons`), with it 8 of 8 passed.
- 2026-12-26: **Test.** Its rounds go on until there were 4 hits and 8 daemons, at most 60 each. With a daemon that ends without a look
  at the state of its tasks it fails (`still running after 120s: wait 0`). With one that ends although somebody else has the lock it
  passes, and so did the old version (2 of 2): `a_daemon_that_ends_itself_keeps_the_commands_out` fails for that one.
- 2026-12-26: **Second test.** `jobs/` is now renamed, in one step, once both jobs have written a file; `Running` comes before a job is
  recorded there, which is the likely writer (not seen). With a thread that writes into the folder all the time the old version failed
  3 of 3 with `Directory not empty`, the new one passed 3 of 3.
- 2026-12-26: by mistake 66 tests instead of 2 ran directly, outside the queue, 8 times, for about 3 minutes (a filter that
  was too wide).
- 2026-12-26: `cargo build`, `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check` pass. The CI of this state on the
  temporary branch, run 51956516348, is green in all four jobs (macOS: 224 passed in 255 s).
- 2026-12-26: run 51956493469, the integration tests four times one after the other on GitHub's Mac: 224 passed each time, in 234 to
  253 s, with 9 to 15 hits and 18 to 24 daemons. No test ran for more than 60 s. The temporary branch `ci-mac-ending-daemon` is
  deleted, after three runs. The last criterion stays open until the CI has run on `main`.
- 2026-12-26: `scripts/q run -g heavy -- cargo test` on this Mac: task 728 ok (exit 0), ran 1m22s; 116, 3, 224 and 4 passed, none failed.
- 2026-12-26: after the review, two gaps in the tests, and a third one like them. pueue saves its queue after it has started a job, so a
  file that the job writes does not show that the save is over. If a test then blocks or takes away the daemon's folder, the save fails
  and the daemon ends, with the job. Now these tests wait for the job's file and for `Running` in the queue file:
  - `end_unsaved`, the helper of `a_job_that_ended_while_the_queue_could_not_be_saved_keeps_its_result` and
    `a_result_that_could_not_even_be_noted_is_unknown`. The first repair here had dropped the wait for `Running`.
  - `linux::a_daemon_whose_directory_is_gone_gets_no_second_one`. It had failed once in a full run on Linux (`left: Some(0)`,
    `right: Some(2)`), which has the same cause.
  - `a_daemon_whose_directory_was_moved_does_not_end_under_its_job` (`the job was killed`), found by looking through all places in
    `tests/integration.rs` that move, remove or block files. No other one does it right after a job's own sign of life.
- 2026-12-26: shown with a copy of pueue 4.0.5 (`--config patch.crates-io...`, not committed) that saves late after a start. Failed
  rounds, before and after: `a_job_that_ended_...` 2 of 4 and 0 of 6 (30 ms, macOS); `..._is_gone_...` 4 of 6 and 0 of 6 (15 ms, Linux);
  `..._was_moved_...` 4 of 16 and 0 of 20 (20 to 40 ms, macOS). With 100 ms (Linux) and 200 ms (macOS) the old tests passed too:
  the save then comes after the critical moment. `a_result_that_could_not_even_be_noted_is_unknown` passed 3 of 3 after it (30 ms).
- 2026-12-26: merged and closed. Review verdict: approve with changes (at 30ca81f); both follow-ups done in tests and this log, nothing
  under `src/` changed after it. What changed: `wait` looks at its task while it still holds the lock after it had to start the daemon,
  and the tests named above no longer depend on the speed of the machine. Checks after the rebase on `main` (15cfd3d): `cargo build`,
  `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check` and `cargo test --no-run` exit 0;
  `scripts/q run -g heavy -- cargo test` exit 0 (task 751); clippy and `cargo test` on Linux in OrbStack exit 0 (task 752).
  The last criterion can only be met after the push: the orchestrator checks it when the review pack is brought up to date.
- 2026-12-26: the CI on `main` after the merge, run 51965106988 (c531250), is green in all four jobs: macOS (224 passed in
  `tests/integration.rs`, in 248 s), Linux with and without a user manager, and the oldest Rust. The last criterion is met.
