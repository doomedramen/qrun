---
title: Name a test for every statement about the daemon
status: done
milestone: 2. Hardened
priority: P2
area: tests
created: 2026-12-24
raised-by: agent
owner: loop-implementer
branch: 2026-12-24-tests-for-the-daemon
rejections: 0
blocked-by: 2026-12-24-tests-for-the-commands.md, 2026-12-24-job-reading-input-hangs.md, 2026-12-24-queue-file-cannot-be-saved.md, 2026-12-24-daemon-upgrade.md, 2026-12-24-unreadable-queue-file.md, 2026-12-24-say-when-a-sandbox-blocks-qrun.md, 2026-12-24-suite-passes-on-linux.md, 2026-12-24-linux-daemon-outlives-its-caller.md, 2026-12-24-end-what-a-finished-job-leaves.md, 2026-12-24-another-home-is-another-queue.md, 2026-12-24-linux-second-daemon-beside-a-lost-one.md, 2026-12-24-log-of-a-live-daemon-deleted.md, 2026-12-24-cancelled-job-goes-on.md, 2026-12-25-submit-as-the-first-process-of-a-container.md, 2026-12-25-macos-ends-a-stopped-job-early.md, 2026-12-25-group-with-a-process-of-another-user.md, 2026-12-25-two-tests-fail-now-and-then-on-macos.md
---

## Problem

`docs/features/daemon.md` makes the most statements of all feature docs, for two systems and three ways
of launching, and has no "Works when" section. The milestone asks for a named test for each.

## Acceptance criteria

- [x] `docs/features/daemon.md` ends with "Works when" in the form that `docs/README.md` ("Writing a doc")
      describes: for each section the tests, and whether a test runs on macOS only, on Linux only or on
      both.
- [x] Every statement was looked at, and the test named for it fails if the statement is made false.
      Statements without a test get one. The log lists the tests that were added.
- [x] What cannot be tested (a logout, a restart of the machine, the sandbox of a real agent) is listed as
      not tested, with the reason and where it was shown by hand, if it was.
- [x] The check from `2026-12-24-tests-for-the-commands.md` covers `daemon.md` too.
- [x] The last run of the CI on `main` before this ticket is green on macOS and Linux (`gh run list --branch
      main`). The log names the run.
- [x] The whole suite still takes less than 5 minutes in the queue (`.loop/local.md`). The log gives the
      time.
- [x] `a_daemon_that_ends_itself_keeps_the_commands_out` fails for a daemon that takes the lock in only some
      of its ends. It now allows 100 rounds (`round < 100`), so that a daemon that takes it in 1 of 8 ends would
      nearly always pass; about 20 rounds would do.
- [x] Every test that waits for a job has a limit after which it fails and says what it waited for. Seen:
      with a daemon that ends under its jobs, `no_job_is_lost_or_run_twice...` hung for more than 5 minutes
      instead of failing.
- [x] A test fails when the daemon ends itself long before its idle limit. None does now (tried with the
      limit divided by 1000).
- [x] The comment in `an_idle_daemon_ends_itself_and_keeps_the_results` (`tests/integration.rs`) gives the
      reason for the `go` file as it is now. It still says that `submit` can return seconds late because of an
      inherited pipe, which is out of date. The `go` file stays.
- [x] A test fails if the next job of the group can start before the cleanup of the finished one is over: with a cleanup
      made slow on purpose.

## Notes

- Tests that need launchd are in `mod launchd` in `tests/integration.rs`.

## Log

- 2026-12-24: filed in the plan of milestone 2. It comes last, after the tickets that change this doc.
- 2026-12-24: waits for `2026-12-24-end-what-a-finished-job-leaves.md` too, which changes this doc.
- 2026-12-24: three criteria added from the review of
  `2026-12-24-two-unsteady-tests-of-the-idle-daemon.md`.
- 2026-12-24: the last criterion added from the review of
  `2026-12-24-test-commands-wait-for-foreign-children.md`.
- 2026-12-25 (orchestrator): from the review of `2026-12-24-tests-for-the-commands`: when `daemon.md` is taken into the
  second check of `tests/docs.rs`, let that test also refuse a named test that is marked `#[ignore]` or stands inside
  `/* */`. Now it accepts both; neither hides a named test today.
- 2026-12-25 (merger): criterion added from the review of `2026-12-24-end-what-a-finished-job-leaves`: `end_left` run in a thread
  of its own, so that pueue no longer waits for it, still passed all new tests in 3 of 3 rounds. The order is right today (pueue
  4.0.5 logs the end under its lock, before it saves and starts), so this only bites at an update or a refactor. The record
  `docs/decisions/2026-12-25-a-finished-job-is-cleaned-up-as-pueue-notes-its-end.md` says that tests fail if the line changes:
  that holds for the words, not for the moment.
- 2026-12-26 (orchestrator): from the review of `2026-12-25-submit-as-the-first-process-of-a-container`, both for
  `docs/features/daemon.md`: (1) "Errors": if only the socket file is deleted, the line is still `no answer in 10s from
  process N`, without the advice to `kill`; narrow the sentence or add the advice. (2) The macOS test
  `a_running_daemon_is_never_stopped` is not named.
- 2026-12-26 (orchestrator): `2026-12-26-each-job-gets-its-share-of-the-time` changes how the 3 seconds are shared, and brings
  its own tests. If it is not done yet, leave those statements to it and say so in the log.
- 2026-12-26, implementer. Every statement of `docs/features/daemon.md` was compared with the tests. "Works when" goes section by
  section and says macOS or Linux where a test runs on one only; "Not tested" gives the reason and the trial by hand. The names that
  stood in the text have moved there, as in the other docs, but for three bullets on the 3 seconds, which
  `2026-12-26-each-job-gets-its-share-of-the-time` changes. Those statements were left to that ticket.

  Tests added in `tests/integration.rs`:
  - `the_next_job_does_not_start_while_the_one_before_it_is_cleaned_up`: the daemon reads the records of its jobs for the cleanup, and
    here one of them is a pipe that the test holds open. No timing: the test knows when the daemon is in the cleanup.
  - `a_command_with_the_home_of_another_user_says_that_jobs_can_overlap`: only the pure function had a test.
  - `a_command_that_is_ended_while_the_daemon_starts_is_no_matter_for_the_next_one` (Linux).

  In `tests/docs.rs`: `a_test_that_does_not_run_is_no_test`. The check now refuses a named test with `#[ignore]` (also in
  `cfg_attr`) or in a comment, and `daemon.md` needs the section like the others.

  Tests that show more than before:
  - `a_daemon_that_ends_itself_keeps_the_commands_out`: the test first holds the lock itself far beyond the idle limit. A daemon that
    does not always take the lock ends then, in the first round. The limit of rounds is 20 instead of 100.
  - `an_idle_daemon_ends_itself_and_keeps_the_results`: not before half of its limit. `an_unfinished_task_keeps_the_daemon_alive`: a
    daemon with the usual limit is there after 3.5 s. The comment on the `go` file gives the reason as it is now.
  - `a_second_daemon_gives_up`: after 5 s, names the process, and has not touched the job of the first one.
    `a_blocked_run_survives_a_stopped_daemon`: also a `wait` with nobody beside it. `what_a_finished_job_leaves_is_ended_with_it`:
    nothing is printed about it. `a_job_sees_nothing_of_the_command_that_started_the_daemon`: the daemon does not have the variables
    either. `a_lost_daemon_of_another_container_is_in_nobodys_way`: there is another folder at the same path, not none.
    `on_linux_a_sandbox_is_what_access_does_not_explain` in `src/sandbox.rs`: also the line.
    `only_a_daemon_that_has_ended_is_replaced`: the other build also runs a job, as a daemon that was told to end is there for a moment.
  - Each `run`, `wait` and other command that waits for a job has 2 minutes. Then it is ended and the test fails with
    `still running after 120s: run -g test -- sh -c sleep 60` (seen below, with groups that stay paused).

  The two corrections from the log above: (1) "Errors" was right and the code was not: a daemon that has only lost its socket now gets
  the same line as any other that cannot be reached, with the `kill` (`unreachable` in `src/daemon.rs`;
  `the_daemon_to_end_by_hand_is_named`). (2) `a_running_daemon_is_never_stopped` is named. Also corrected: `run.md` said that the end of
  what a job leaves running was not built yet.

  Trials: each test that `daemon.md` names for the first time, and each one added or changed, was run against code in which its
  statement is false. In the end each one failed. For names that the doc had before, only some were tried again.
  - The new criteria: a daemon that takes the lock in 1 of 8 ends fails in round 1 (`it ended without the lock`), and so does one that
    decides that once when it starts; the limit divided by 1000 (`only 916ms`, and `the usual limit`); the cleanup in a thread of its own
    (`it has started`). The older test on the cleanup, `the_next_job_starts_once_nothing_is_left_of_the_one_before_it`, still passes with
    that one, as the criterion says. A daemon that ends under its jobs fails `no_job_is_lost_or_run_twice...` in 19 s.
  - Five tests passed with their fault at first and were made stronger: the ones on the variables of the caller, on another folder at
    the same path, on the text for read-only files, on a lone `wait`, and on the daemon of another build.
  - Four trials were wrong, not the test: the fault was in code that is not reached, was undone by the next start, or belonged to
    another statement. They were done again with a fault that fits.
  - `a_lock_of_somebody_else_in_a_sticky_folder_is_no_sandbox` needs root and says `not tested` without it. It was run as root in the
    Linux machine, where it passes, and fails with its fault. The CI does not run it as root.

  Checks: the whole suite in the queue, on macOS 342 tests in 1 min 19 s, on Linux 340 in 1 min 26 s, all ok (both without the wait in the
  queue, about 55 minutes). The rebase after that brought only ticket files. `cargo clippy --all-targets -- -D warnings` on both, `cargo fmt --check`. CI: run 51927575890 (c5ff458),
  the newest on `main`, is green in all four jobs: macOS, Linux with and without a user manager, and the oldest Rust.
- 2026-12-26, implementer: the follow-ups of the review.
  1. The line for a daemon that cannot be reached has the number and the `kill` only if the process with that number is this daemon for
     the caller too (`lost::is_daemon_for`, the check that finds a lost daemon). Otherwise it says that the daemon has to be ended where it
     was started. `no answer in 10s from process N` leaves out an unknown number as well. Test:
     `a_number_from_another_container_is_not_named` (Linux). Without the check it fails with `kill 1`.
  2. Only a socket file that is not there counts as gone. A frozen daemon on macOS that refuses connections gets `no answer in 10s from
     process N: cannot connect to ...`, after 10 seconds, and "Errors" says so. Test:
     `a_frozen_daemon_that_refuses_connections_is_not_called_lost` (macOS). Without the change it fails with the `kill` line.
  3. `only_a_daemon_that_has_ended_is_replaced` has the limit of 2 minutes for each command.
  4. The order of limit and resume is under "Not tested": the wrong order shows only if the daemon looks in the moment between the two.

  By hand on Linux: with a full queue (1025 connections) `qrun status` waits without end. Filed as
  `2026-12-26-linux-full-queue-of-a-frozen-daemon.md`. Also filed: `2026-12-26-kill-advice-of-a-job-without-a-record.md`.

  Checks of the follow-ups: the whole suite in the queue, on macOS 343 tests in 1 min 24 s, on Linux 341 in 1 min 13 s, all ok. After that
  the branch was rebased onto `2026-12-26-each-job-gets-its-share-of-the-time` without a conflict. Its test names moved into "Works
  when", as they do in the other docs. On that state, on both systems: `clippy`, all unit tests, and six integration tests on lost daemons, crashes
  and the cleanup. The whole suite did not run on it. The doc check and `cargo fmt --check` ran on the Mac.
- 2026-12-26 (merger): closed. Changed: `docs/features/daemon.md` has "Works when" and "Not tested", with tests added or made
  stronger for them; `tests/docs.rs` refuses a named test that does not run; the line about a daemon that cannot be reached
  names a process only if it is this daemon for the caller. Review: approved at `9c3df52`. On that commit, already on top of
  `main` (`8994bd0`): `cargo build`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check`, `cargo test --no-run`:
  exit 0. `scripts/q run -g heavy -- cargo test` (task 722): exit 0, 346 tests in 1 min 27 s. Linux:
  `scripts/q run -g heavy -- orb -m qrun-linux bash -lc 'cd ~/mtfd && cargo test'` (task 721): exit 0, 344 tests in 1 min 55 s.
