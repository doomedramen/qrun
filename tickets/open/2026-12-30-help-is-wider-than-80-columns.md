---
title: Fit --help into a terminal of 80 columns
status: open
milestone: 4. After the release
priority: P3
area: cli
created: 2026-12-30
raised-by: agent
owner: unassigned
branch:
rejections: 0
---

## Problem

`qrun COMMAND --help` breaks its lines near 100 columns, whatever the width of the terminal is. In one of 80 columns the terminal breaks them again, in the middle of a word and without the
indent. It is so for `--json` and `--watch` of `status`, for `-g` and `--tail` of `run`, and others. Found in the review of `2026-12-29-help-leaves-arguments-without-a-word.md`.

## Acceptance criteria

- [ ] In a terminal of 80 columns no line of any `--help` is wider than that.
- [ ] A test checks the width for every command.

## Notes

- The command line is read by `clap` (`src/main.rs`). Its feature `wrap_help` asks the terminal for its width, but adds a dependency; a fixed `term_width` of 80 or shorter texts do not.

## Log

- 2026-12-30: filed.
