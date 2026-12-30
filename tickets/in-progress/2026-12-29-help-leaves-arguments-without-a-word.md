---
title: Say in --help what ID, CMD and --json are
status: in-progress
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

- [ ] Each of them has a short description.
- [ ] A usage error is still short (`docs/features/run.md`, "Errors").

## Notes

- `docs/research/2026-12-29-a-variable-with-a-space.md`, part 3.

## Log

- 2026-12-29: filed.
