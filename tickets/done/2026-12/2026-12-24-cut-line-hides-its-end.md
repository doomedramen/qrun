---
title: Show the start and the end of a cut line, and fix what else the review of the output limit found
status: done
milestone: 2. Hardened
priority: P1
area: cli
created: 2026-12-24
raised-by: agent
owner: loop-implementer
branch: 2026-12-24-cut-line-hides-its-end
rejections: 0
---

## Problem

The review of `2026-12-24-long-lines-unbounded-output.md` found four faults in the bounded output of
`run` and `wait` (`docs/features/run.md`, "Output" and "Errors"; `src/tail.rs`; `print_report` in
`src/cmd.rs`).

1. An error at the end of a long line is not shown.
   `qrun run -- perl -e 'print "." x 3000, " error: E0425\n"; exit 15'` prints 500 dots and
   `[N more characters]`, so an agent does not see why its job failed. A cut line should show its start
   and its end, with what is missing named in between. The docs say today that the start is shown, so
   this needs a new decision (`docs/decisions/README.md`).
2. In `print_report` a read error while the lines are printed returns before the result line, against
   `docs/features/run.md`, "Errors". The result line must be printed there too. Read in the code, not
   provoked.
3. A colour code opened in a cut line is never reset, so it runs into the lines after it.
4. The limit on the whole counts code points: 60 lines of emoji pass it with 48,372 UTF-16 units, which
   may be more than the 30,000 characters Claude Code shows. Find out which unit it counts, or count so
   that both fit.

## Acceptance criteria

- [x] A line longer than the limit is printed with its start and its end, and between them a note of how
      many characters are missing. The `perl` command above shows `error: E0425`. A test covers it.
- [x] A decision records how a cut line looks and how much of each end is kept, and
      `docs/features/run.md`, "Output", says so.
- [x] When reading the log fails after lines were already printed, one line on stderr gives the reason,
      the result line is still printed and the exit code is that of the job. A test covers it.
- [x] A cut line that leaves a colour or other attribute open does not change how the lines after it or
      the result line look. A test covers it.
- [x] With the default `--tail`, a report of 60 long lines of emoji stays within the limit in whichever
      unit Claude Code counts, or in both code points and UTF-16 units if that cannot be found out. The
      ticket log says how the unit was found out, `docs/features/run.md` names it, and a test covers it.
- [x] Ordinary output is printed exactly as before.

## Notes

- `docs/decisions/2026-12-24-limit-on-the-whole-report.md` and point 2 of
  `docs/decisions/2026-12-24-milestone-2-details.md`.

## Log

- 2026-12-24: filed by the merger from the review of `2026-12-24-long-lines-unbounded-output.md`.
- 2026-12-24 (implementer): a cut line is its first 250 characters, ` [N more characters] ` and its last
  250, without colour codes (`src/tail.rs`). A read error in the middle prints what was read, the reason
  and the result line (`src/cmd.rs`, `report_to`; `a_read_error_after_the_first_lines_leaves_the_result_line_and_the_exit_code`
  provokes it with a reader that fails in its third pass). Decision
  `docs/decisions/2026-12-24-how-a-cut-line-looks.md`; `docs/features/run.md` and `README.md` updated.
  - Unit of Claude Code: not found out. Its docs (tools reference, "Output limits", and the environment
    variable `BASH_MAX_OUTPUT_LENGTH`), read today, only say "characters". So the report is counted in
    UTF-16 units, of which there are never fewer than code points: both fit.
    `a_report_has_at_most_25000_characters_by_default` covers 60 long lines of emoji.
  - `qrun run -- perl -e 'print "." x 3000, " error: E0425\n"; exit 15'` shows `error: E0425`, exit 15.
  - Lines of 200 MB, `qrun wait ID` on the saved result, release build, before and after: 7.8 MB and
    8.2 MB of memory; 0.5 s and 1.4 s for plain text, 3.5 s and 6.7 s for random bytes.
  - `cargo build`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check`: pass.
    `scripts/q run -g heavy -- cargo test`: exit 0 (108 integration and 6 `q` tests shown; `cargo test --lib`: 56 passed).
- 2026-12-24: closed by the merger. A cut line shows its start and its end, and `run` and `wait` always print the result line. Review: approve with changes, the changes filed as item 10 of `2026-12-24-small-cli-faults.md`. After the rebase onto `main`: `cargo build`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check` and `cargo run -- status` exit 0; `scripts/q run -g heavy -- cargo test` exit 0, 116 integration and 4 `scripts/q` tests and the unit tests passed.
