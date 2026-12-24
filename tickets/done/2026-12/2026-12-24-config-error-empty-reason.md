---
title: Give a reason when the TOML parser's error message is empty
status: done
milestone: 1. Agreed behaviour
priority: P3
area: cli
created: 2026-12-24
raised-by: agent
owner: unassigned
branch:
rejections: 0
---

## Problem

`syntax_error` in `src/config.rs` prints the TOML parser's message as the reason. For a
config file that ends right after `gpu =` with no final newline that message is empty,
so the output is `qrun: bad config: line 2:` with no reason.
`docs/features/groups.md` promises `line N: REASON`. Noticed in review of
`2026-12-24-config-errors-one-line`.

## Acceptance criteria

- [ ] When the parser's message is empty, the line carries a fallback reason.
- [ ] A unit test covers a file ending right after `gpu =` with no final newline.

## Log

- 2026-12-24: filed.
- 2026-12-24: closed without work of its own; its criteria moved to
  `2026-12-24-config-silently-ignored.md`.
