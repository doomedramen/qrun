---
title: Let the table of `status` show no code for the terminal that stands in a command
status: done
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

- [x] The table of `status` and the line of a saved result show each control character (`char::is_control`) as a space, and `--json` is as before.
- [x] `docs/features/status.md`, "Table", says so, with a named test.
- [x] What is not needed twice any more in `src/watch.rs` and `src/main.rs` is gone.

## Notes

- Found with `2026-12-26-status-watch-for-people.md`.

## Log

- 2026-12-27 (implementer): filed.
- 2026-12-29 (implementer): `fmt::plain` shows each control character (`char::is_control`: C0, DEL and C1) as a space, and `cell`, `cell_start` and
  `cell_end` use it. So it holds for the table, the line of a saved result, the lines of `cancel` about jobs that go on, the notes of `run` and `submit`,
  and a usage error, whose own replacing is gone, as is that of `fit_width`. Other places that show a path or what another program said:
  - stderr: `out::stderr` makes each line plain, and `out::error` the whole error. All that qrun writes there goes through these two, except the
    fixed line of `src/stopped.rs`, which holds only a number. So no error or note has to think of it.
  - stdout: the reason why a job did not start (also one saved by an older qrun), the path of the log in the last line of a report, and the reason in
    `--watch` when the daemon does not answer.
  - As before: `--json` (JSON escapes only C0, so DEL and C1 are in it as they are), the saved `.json` files, a job's own output, and the path that
    `log` prints, because programs open it. It holds the folder of qrun's logs, never the directory of a job.
- 2026-12-29 (implementer): characters such as U+202E (right to left), U+2066, U+200B or U+200D stay as they are. They are no control characters and
  begin no code: they cannot move the cursor, erase or colour anything, and their effect ends with the line. Names in Arabic, Hebrew or Persian and
  emoji need some of them. `fmt::columns` counts the width of each already. What stays possible: a terminal that orders text by direction can show the
  rest of one row, also the command, in another order. `--json` has the text in its order. Replacing only the overrides would be a rule of its own that
  this ticket does not ask for.
- 2026-12-29 (implementer): new tests: `no_code_in_a_name_or_a_command_reaches_the_terminal` (group, project, directory and command, in the table, the
  notes, a saved result, a job that did not start, a bad directory and a bad config; `--json` as before),
  `a_control_character_is_a_space_in_every_text_of_a_list` and `a_report_shows_no_code_of_a_path`. All three fail when `plain` replaces only line
  breaks, as before, and pass with the change (`cargo test --lib -- fmt:: cmd::tests::a_report`, `cargo test --test integration no_code_in`).
  `a_watch_draws_the_table_of_status_again_in_place` now compares with the table of `status` as it is.
- 2026-12-29 (implementer): checks on macOS: `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check` clean, `cargo build` ok;
  `scripts/q run -g qrun-mac -- gtimeout 600 cargo test` at bb431bd: exit 0, no failure, the integration tests 269 passed. After it only the line
  breaks of one comment in `src/watch.rs` changed. Not run on Linux: nothing here depends on the system.
- 2026-12-29: closed by the merger. Merged: control characters of a command or a path are shown as spaces. Review: approve. Evidence on the stack (c6b675c): `cargo build`, `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check` exit 0; Mac task 1368 (group `qrun-mac`) and Linux task 1369 (group `qrun-linux`, clippy first), `cargo test`, both exit 0.
