---
title: Name a test for every statement about the daemon
status: in-progress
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

- [ ] `docs/features/daemon.md` ends with "Works when" in the form that `docs/README.md` ("Writing a doc")
      describes: for each section the tests, and whether a test runs on macOS only, on Linux only or on
      both.
- [ ] Every statement was looked at, and the test named for it fails if the statement is made false.
      Statements without a test get one. The log lists the tests that were added.
- [ ] What cannot be tested (a logout, a restart of the machine, the sandbox of a real agent) is listed as
      not tested, with the reason and where it was shown by hand, if it was.
- [ ] The check from `2026-12-24-tests-for-the-commands.md` covers `daemon.md` too.
- [ ] The last run of the CI on `main` before this ticket is green on macOS and Linux (`gh run list --branch
      main`). The log names the run.
- [ ] The whole suite still takes less than 5 minutes in the queue (`.loop/local.md`). The log gives the
      time.
- [ ] `a_daemon_that_ends_itself_keeps_the_commands_out` fails for a daemon that takes the lock in only some
      of its ends. It now allows 100 rounds (`round < 100`), so that a daemon that takes it in 1 of 8 ends would
      nearly always pass; about 20 rounds would do.
- [ ] Every test that waits for a job has a limit after which it fails and says what it waited for. Seen:
      with a daemon that ends under its jobs, `no_job_is_lost_or_run_twice...` hung for more than 5 minutes
      instead of failing.
- [ ] A test fails when the daemon ends itself long before its idle limit. None does now (tried with the
      limit divided by 1000).
- [ ] The comment in `an_idle_daemon_ends_itself_and_keeps_the_results` (`tests/integration.rs`) gives the
      reason for the `go` file as it is now. It still says that `submit` can return seconds late because of an
      inherited pipe, which is out of date. The `go` file stays.
- [ ] A test fails if the next job of the group can start before the cleanup of the finished one is over: with a cleanup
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
