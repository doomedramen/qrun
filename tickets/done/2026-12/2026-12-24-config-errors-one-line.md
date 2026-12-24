---
title: Print config errors as one line with the qrun prefix
status: done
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

- [x] A bad config (TOML syntax error or bad limit) prints exactly one line starting
      `qrun:`, exit 125. Test for each.
- [x] The message quoted in `docs/features/groups.md` and in the open ticket
      `2026-12-24-config-sets-group-limit.md` matches the new one.
- [x] Build, test (through the queue prefix), clippy and fmt pass.

## Log

- 2026-12-24: filed.
- 2026-12-24: done. `src/config.rs` builds every config error as one line starting
  `qrun: bad config:`; a syntax error gives the line number and the parser's reason
  (`docs/decisions/2026-12-24-config-syntax-error-line.md`). Updated
  `docs/features/groups.md` and the message quoted in
  `2026-12-24-config-sets-group-limit.md`. Evidence:
  - Before the change, `agentq run -g heavy -- cargo test --test integration config_`:
    both new tests failed (no prefix; 7 lines instead of 1).
  - `cargo build`: ok. `agentq run -g heavy -- cargo test`: 13 unit and 7 integration
    tests passed, none failed (exit 0).
  - `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check`: clean.
  - `qrun run -- true` with `gpu = = 1` on line 2 of the config printed only
    ``qrun: bad config: line 2: invalid string, expected `"`, `'` ``, exit 125.
  - Raised `2026-12-24-config-silently-ignored.md`.
- 2026-12-24: merged. Review approved. Rebased onto `main`; `cargo build`,
  `agentq run -g heavy -- cargo test`, `cargo clippy --all-targets -- -D warnings` and
  `cargo fmt --check` all exit 0. Follow-ups: `2026-12-24-config-error-empty-reason.md`
  and a criterion in `2026-12-24-config-sets-group-limit.md`.
