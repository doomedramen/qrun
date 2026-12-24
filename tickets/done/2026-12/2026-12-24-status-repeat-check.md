---
title: Answer a repeated status check with one "do not poll" line
status: done
milestone: 1. Agreed behaviour
priority: P1
area: cli
created: 2026-12-24
raised-by: agent
owner: loop-implementer
branch: 2026-12-24-status-repeat-check
rejections: 0
blocked-by: 2026-12-24-built-in-daemon.md
---

## Problem

Agents poll `qrun status` instead of waiting for their task. The human names this as
one of the biggest problems in real use: every poll wakes the agent and costs tokens.
`docs/features/status.md` ("A repeated check") now requires `status` to answer a
repeat with one line. Today `cmd::status` in `src/cmd.rs` always prints the table.

## Acceptance criteria

- [x] With stdout not a terminal, a second `status` within 5 minutes, with the same
      queued and running tasks in the same states, prints only
      `qrun: no change since T ago; do not poll, a wait returns when its task is done`
      and exits 0. Integration test.
- [x] A task added, finished, cancelled or changing state between the two calls makes
      the second call print the table.
- [x] A previous call 5 minutes ago or more makes the next call print the table. Test
      by writing an old time into the state file, not by sleeping.
- [x] An empty queue: first call `qrun: queue empty`, repeat the one line.
- [x] `status --json` always prints the full JSON and does not count as a previous
      call.
- [x] The state is kept in `status-last` in the cache directory; a missing or
      unreadable file means the table is printed, never an error.
- [x] The terminal case is covered by a unit test of the deciding function (the
      integration tests have no terminal).
- [x] Each new test fails on the commit before the change.
- [x] `README.md` describes the behaviour under `status` and in the "For agents"
      block; the "Not yet built" note is removed from `docs/features/status.md`.

## Notes

Every integration test has a daemon of its own (`2026-12-24-built-in-daemon.md`), so no
other job can change what `status` shows. Read the "Details" list
in the feature doc: a call answered with the one line does not count as the previous
call.


`docs/features/status.md`, `docs/decisions/2026-12-24-status-repeat-check.md`,
`docs/knowledge.md` ("Agents poll instead of waiting").

## Log

- 2026-12-24: filed.
- 2026-12-24 (implementer): built. New `src/status_last.rs` holds the file
  (`status-last`, JSON) and the deciding function `Shown::repeats`; `cmd::status` asks it
  after the `--json` branch and saves after the table is printed. Docs: README (behaviour
  notes and "For agents"), `status.md`, `architecture.md`, `knowledge.md`.
  Evidence:
  - `agentq run -g heavy -- cargo test`: exit 0, 23 unit and 40 integration tests passed,
    5 of the integration tests and 3 of the unit tests new.
  - The new integration tests with `src/cmd.rs` from `main`
    (`cargo test --test integration status_`): 0 passed, 5 failed, each for want of the
    one line. The 3 unit tests cannot exist there: they test the new module.
  - A pure change of state (same tasks) is made in the integration test by editing the
    state in `status-last`, and is covered by the unit test
    `any_difference_in_the_tasks_counts`; the real queued-to-running change in the same
    test comes together with the end of the task before it.
  - `cargo build`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check`: pass.
  - `cargo run -- status` twice, with a `QRUN_HOME` of its own: `qrun: queue empty`, then
    `qrun: no change since 0.5s ago; do not poll, a wait returns when its task is done`,
    both exit 0. Then under `script` (a terminal): `qrun: queue empty` again.
- 2026-12-24: merged and closed. A repeated `status` call is answered with one line
  (`src/status_last.rs`). After rebasing on `main` (one conflict in the path table of
  `docs/architecture.md`, both changes kept): `cargo build`, `agentq run -g heavy -- cargo test`
  (30 unit, 54 integration tests) and
  `cargo clippy --all-targets -- -D warnings && cargo fmt --check` all exit 0. Review verdict:
  approve, no follow-ups.
