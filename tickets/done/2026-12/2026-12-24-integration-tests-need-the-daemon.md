---
title: Make the integration tests fail, not skip, when the pueue daemon is down
status: done
milestone: 1. Agreed behaviour
priority: P1
area: tests
created: 2026-12-24
raised-by: agent
owner: unassigned
branch:
rejections: 0
blocked-by: 2026-12-24-rename-to-qrun.md
---

## Problem

`tests/integration.rs` skips every test with a note when the pueue daemon is down
(`Env::new` returns `None`). `cargo test` then passes without testing anything, so a
green check is not evidence (L10, L11). The quality bar in `docs/goals.md` asks for a
test per behaviour against the real daemon.

## Acceptance criteria

- [ ] With the daemon down, each integration test fails with one clear line naming the
      fix (the same hint qrun prints for a stopped daemon, not a second copy of the text).
- [ ] Setting `QRUN_TEST_ALLOW_SKIP=1` restores the skip, for machines without pueue.
- [ ] With the daemon up, `agentq run -g heavy -- cargo test` (the queue prefix in `.loop/config.toml`) passes as before.
- [ ] `docs/architecture.md` says, under a "Testing" heading, that the integration
      tests need a running daemon, use a private group per test process, and how to
      allow the skip.

## Notes

Never stop the shared daemon to test this. Point the test at a daemon that does not
exist (`QRUN_PUEUE` or `PUEUE_CONFIG_PATH`).


`docs/goals.md` (Quality bar). The test command is heavy: run it through the queue
prefix in `.loop/config.toml`.

## Log

- 2026-12-24: filed.
- 2026-12-24: closed without work. With the built-in daemon every test has a daemon of its
  own and nothing is left to skip. Its aim is a criterion of `2026-12-24-built-in-daemon.md`.
