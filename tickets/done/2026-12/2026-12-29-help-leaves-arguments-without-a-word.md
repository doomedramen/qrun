---
title: Say in --help what ID, CMD and --json are
status: done
milestone: 3. Released
priority: P3
area: cli
created: 2026-12-29
raised-by: agent
owner: loop-implementer
branch: 2026-12-29-error-lines-that-do-not-name-the-cure
rejections: 0
---

## Problem

`--help` lists these with nothing behind them, because the fields in `src/main.rs` have no doc comment:

- `<CMD>...` of `run` and `submit`;
- `<ID>` of `wait`, `log` and `cancel`: not that it is the number that `run` and `submit` print;
- `--json` of `status`: not that it is always complete, which is why the block sends agents to it.

Seen with `qrun COMMAND --help`, 0.2.0. Everything else in the help texts is true.

## Acceptance criteria

- [x] Each of them has a short description.
- [x] A usage error is still short (`docs/features/run.md`, "Errors").

## Notes

- `docs/research/2026-12-29-a-variable-with-a-space.md`, part 3.

## Log

- 2026-12-29: filed.
- 2026-12-30: done. `CMD`, `ID` and `--json` have a line each. New test `help_says_what_each_argument_is`, which fails without them;
  `a_usage_error_is_short_whatever_the_arguments_are` passes unchanged.
  Checks for the three tickets of this branch together, on the final code: `scripts/q run -g qrun-mac -- gtimeout 600 cargo test` on macOS, exit 0, ran 1m48s
  (299 tests in `tests/integration.rs`, 185 in `src`); `cargo build`, `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check` pass, a few seconds each.
- 2026-12-30: after the review, `--json` says `always in full, with the ids`: at a terminal a repeated `status` prints the table, so the old words were not true there.
  The width of the help is `2026-12-30-help-is-wider-than-80-columns.md`.
- 2026-12-31: closed by the merger. Five rare errors name what is wrong and what to do, errors about a job that may still show up name `status --json`, and `--help` says what `ID`, `CMD` and `--json` are. The checks of the stack are in the log of the first ticket closed today, and here: 1e0c3b9, macOS 539 and Linux 547 passed, 0 failed. Review: approved.
