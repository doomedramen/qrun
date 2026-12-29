---
title: Find out why two tests failed in one run on a Mac
status: done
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

In one full run on macOS (`scripts/q run -g heavy -- gtimeout 600 cargo test`, 2026-12-29, on branch
`2026-12-26-kill-advice-of-a-job-without-a-record` at `cd5bf5f`, which changes only messages) two tests in `tests/integration.rs`
failed (262 passed, 395 s). Two things were unusual in that run, and nobody has shown which of them did it:

- The machine, with 10 cores, had a load of about 28, from work outside the queue.
- About 17 s after the run began, a `cargo build` in the same worktree replaced `target/debug/qrun`, the program under test, with that of
  `e177fd2`. The integration tests had just begun then, and both tests are among the first by name.

The failures:

- `a_daemon_whose_directory_was_moved_does_not_end_under_its_job`: `left: Some("50470")`, `right: Some("50051")`, right after its
  `submit`. The likely cause, from reading the test: its daemon ends after 500 ms without a job (`idle_limit(500)`), and here the
  `submit` came later than that, so it started a new daemon.
- `a_command_that_begins_with_a_dash_is_a_command`: `still running after 120s: run -g test -- +x -a b c`. The cause is not known. The
  three commands before it in the same test (`-g gpu true`, `-c`, `--`) had ended. What the `run` that hung had printed is not known,
  because `ended_in_time` does not show it. If it was neither the load nor the replaced program, it is a fault of qrun.

Together they then passed 6 of 6 rounds alone, under a load of 30 to 38, and the next full run (at `8725ac6`) was green, with a load of
about 6 at its end. Nothing was built during either.

## Acceptance criteria

- [x] The first test does not depend on how fast its `submit` comes.
- [x] It is known why the `run` of the second one took 120 s: shown to be the load or the replaced program, or a ticket for the fault in qrun.

## Log

- 2026-12-29: raised in the work on `2026-12-26-kill-advice-of-a-job-without-a-record.md`, which touches neither test.
- 2026-12-29 (merger): cause: macOS's scan of the new program; very likely, since the log does not name the file; the repairs are in 2026-12-28-a-test-gives-up-before-its-job-has-started.md
