---
title: Let the table of `status` show no code for the terminal that stands in a command
status: in-progress
milestone: 3. Released
priority: P3
area: cli
created: 2026-12-27
raised-by: agent
owner: loop-implementer
branch: 2026-12-27-status-prints-codes-of-a-command-raw
rejections: 0
---

## Problem

`fmt::cell` puts a text on one line by replacing newlines and carriage returns only. Every other control character of a command, a
directory or a group goes to the terminal as it is. With `qrun submit -- echo $'\033[31mred'` queued, `qrun status` prints
`echo '^[[31mred'` with a real ESC: at a terminal all that follows is red, and other codes could hide or overwrite rows. The same function
shows the command in the line of a saved result (`wait`, `log`).

`status --watch` shows each of them as a space (`fit_width` in `src/watch.rs`), and so does a usage error (`short_usage_error` in `src/main.rs`).

## Acceptance criteria

- [ ] The table of `status` and the line of a saved result show each control character (`char::is_control`) as a space, and `--json` is as before.
- [ ] `docs/features/status.md`, "Table", says so, with a named test.
- [ ] What is not needed twice any more in `src/watch.rs` and `src/main.rs` is gone.

## Notes

- Found with `2026-12-26-status-watch-for-people.md`.

## Log

- 2026-12-27 (implementer): filed.
