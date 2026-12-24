---
title: Answer a repeated status check with one "do not poll" line
status: open
milestone: 1. Agreed behaviour
priority: P1
area: cli
created: 2026-12-24
raised-by: agent
owner: unassigned
branch:
rejections: 0
blocked-by: 2026-12-24-integration-tests-need-the-daemon.md
---

## Problem

Agents poll `qrun status` instead of waiting for their task. The human names this as
one of the biggest problems in real use: every poll wakes the agent and costs tokens.
`docs/features/status.md` ("A repeated check") now requires `status` to answer a
repeat with one line. Today `cmd::status` in `src/cmd.rs` always prints the table.

## Acceptance criteria

- [ ] With stdout not a terminal, a second `status` within 5 minutes, with the same
      queued and running tasks in the same states, prints only
      `qrun: no change since T ago; do not poll, a wait returns when its task is done`
      and exits 0. Integration test.
- [ ] A task added, finished, cancelled or changing state between the two calls makes
      the second call print the table.
- [ ] A previous call 5 minutes ago or more makes the next call print the table. Test
      by writing an old time into the state file, not by sleeping.
- [ ] An empty queue: first call `qrun: queue empty`, repeat the one line.
- [ ] `status --json` always prints the full JSON and does not count as a previous
      call.
- [ ] The state is kept in `status-last` in the cache directory; a missing or
      unreadable file means the table is printed, never an error.
- [ ] The terminal case is covered by a unit test of the deciding function (the
      integration tests have no terminal).
- [ ] Each new test fails on the commit before the change.
- [ ] `README.md` describes the behaviour under `status` and in the "For agents"
      block; the "Not yet built" note is removed from `docs/features/status.md`.

## Notes

`status` lists every group of the daemon, and `cargo test` itself runs as a queued
task on the shared daemon, so these tests cannot use the shared daemon: other jobs
would change the state. Use a private pueue daemon (`PUEUE_CONFIG_PATH`; research
found it works) or a fake pueue binary through `QRUN_PUEUE`. Read the "Details" list
in the feature doc: a call answered with the one line does not count as the previous
call.


`docs/features/status.md`, `docs/decisions/2026-12-24-status-repeat-check.md`,
`docs/knowledge.md` ("Agents poll instead of waiting").

## Log

- 2026-12-24: filed.
