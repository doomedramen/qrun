---
title: Find out why two tests fail on a Mac under heavy load
status: open
milestone: 3. Released
priority: P2
area: tests
created: 2026-12-29
raised-by: agent
owner: unassigned
branch:
rejections: 0
---

## Problem

In one full run on macOS two tests in `tests/integration.rs` failed (262 passed, 395 s, on a machine with 10 cores and a load of
about 28 from work outside the queue):

- `a_daemon_whose_directory_was_moved_does_not_end_under_its_job`: `left: Some("50470")`, `right: Some("50051")`, right after its
  `submit`. The likely cause, from reading the test: its daemon ends after 500 ms without a job (`idle_limit(500)`), and here the
  `submit` came later than that, so it started a new daemon.
- `a_command_that_begins_with_a_dash_is_a_command`: `still running after 120s: run -g test -- +x -a b c`. The cause is not known. The
  two commands before it in the same test had ended. If it was not the load, it is a `run` that hangs, and so a fault of qrun.

Together they then passed 6 of 6 rounds alone, under a load of 30 to 38.

## Acceptance criteria

- [ ] The first test does not depend on how fast its `submit` comes.
- [ ] It is known why the `run` of the second one took 120 s: shown to be the load, or a ticket for the fault in qrun.

## Log

- 2026-12-29: raised in the work on `2026-12-26-kill-advice-of-a-job-without-a-record.md`, which touches neither test.
