---
title: Print config errors as one line with the qrun prefix
status: in-progress
milestone: 1. Agreed behaviour
priority: P2
area: cli
created: 2026-12-24
raised-by: agent
owner: loop-implementer
branch: 2026-12-24-config-errors-one-line
rejections: 0
---

## Problem

`Config::parse` in `src/config.rs` returns errors as `bad config: ...` with no `qrun:`
prefix, and a TOML syntax error prints 6 lines. `docs/features/run.md` (Errors) says a
bad config is one line. This predates the rename.

## Acceptance criteria

- [ ] A bad config (TOML syntax error or bad limit) prints exactly one line starting
      `qrun:`, exit 125. Test for each.
- [ ] The message quoted in `docs/features/groups.md` and in the open ticket
      `2026-12-24-config-sets-group-limit.md` matches the new one.
- [ ] Build, test (through the queue prefix), clippy and fmt pass.

## Log

- 2026-12-24: filed.
