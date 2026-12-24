---
title: Bound the size of the printed output, not only its number of lines
status: done
milestone: 2. Hardened
priority: P1
area: cli
created: 2026-12-24
raised-by: agent
owner: loop-implementer
branch: 2026-12-24-long-lines-unbounded-output
rejections: 0
---

## Problem

`run` and `wait` print the last N lines, however long a line is. A job that printed one line of
2,000,000 characters made `qrun run` print 2,000,150 bytes, and a progress bar of 5000 updates
(each starts with `\r`, so all are one line) made it print 179,049 bytes, of which a terminal
would still show 41. `docs/goals.md` lists unbounded output under "Must never happen", and small
output is the second priority. Steps to see it:
`qrun run -- perl -e 'print "x" x 2000000' | wc -c`.

## Acceptance criteria

The behaviour is decided: `docs/features/run.md`, "Output".

- [x] `run` and `wait` print at most 500 characters of a line, then ` [N more characters]`, and the
      header names the full log. A character is never cut in two.
- [x] Of a line that was overwritten with `\r`, only the last text written is printed. A line that ends
      in `\r\n` is printed whole.
- [x] Ordinary output (60 lines of up to 200 characters) is printed exactly as before.
- [x] With the default `--tail`, everything `run` or `wait` prints stays under a limit for the whole that is
      safely below 30,000 characters; the oldest lines are left out first and the header counts what
      is shown. Claude Code shows only the first 2,000 characters of a longer output, without the result
      line, and 60 lines of 500 come to about 31,500. `docs/features/run.md` and a decision that amends
      point 2 of `docs/decisions/2026-12-24-milestone-2-details.md` give the number.
- [x] The saved log and `log --print` still hold the exact bytes.
- [x] `run`, `wait` and `log --print` do not hold the whole log in memory. The test of the 500
      characters covers a line that is longer than the buffer.
- [x] Each behaviour has a test that fails on the commit before the change.

## Notes

- `docs/research/2026-12-24-use-it-as-an-agent.md`, part 2.
- For the limit on the whole: `docs/research/2026-12-24-waiting-in-each-harness.md`, part 5. It proposes 25,000.
- `report` in `src/cmd.rs`, `tail_lines` in `src/fmt.rs`. Cut at a character, not inside one.
- `report` reads the whole file, turns it into text and copies its lines: edge case 9 of
  `docs/research/2026-12-24-spec-research.md`.

## Log

- 2026-12-24: filed from the research turn on using qrun as an agent.
- 2026-12-24: plan of milestone 2: the limit decided; memory added, because it is the same function.
- 2026-12-24: limit on the whole output added by the research turn on agent harness conventions.
- 2026-12-24 (implementer): new `src/tail.rs` reads a log in pieces and gives the header and the last lines;
  `report` in `src/cmd.rs` uses it, and `log --print` reads in pieces itself. `tail_lines` is gone. `--tail`
  has no default value any more, so that a number that the caller names can be told from none: only without
  one does the limit of 25,000 characters for the whole apply
  (`docs/decisions/2026-12-24-limit-on-the-whole-report.md`).
- Two things that came with it. A log is now read for as long as its reader takes, so `save_output` replaces
  the file (`.part`, then a rename) and no longer writes into one that is being read. And a log that cannot
  be read is an error line instead of `no output`. One difference in ordinary output: a job that prints
  nothing but one empty line gets that line printed; before, only the header `1 line` was.
- Tests, each run on the `src` of `main` too: `a_long_line_is_cut_and_the_log_keeps_it` (printed 2,000,017
  bytes there), `of_an_overwritten_line_only_the_last_text_is_printed`,
  `a_report_has_at_most_25000_characters_by_default` (36,226 there), `a_log_is_never_held_in_memory` (412 MB
  there for a log of 100 MB; the test now uses 40 MB) and
  `a_log_that_cannot_be_read_is_one_line_and_keeps_the_exit_code` fail there. `ordinary_output_is_printed_as_it_is`
  passes on both, as it must. `a_log_that_is_read_does_not_change` passes there, where the whole log was in
  memory; it fails (1,000,005 bytes for 1,000,000) when `save_output` writes in place. The line that is longer
  than the buffer of 64 KB: unit test `a_line_can_be_longer_than_a_piece`.
- By hand, release build, logs of 200 MB, `wait ID`: 8 MB of memory (before 730 to 807 MB). 20 million lines
  took 0.75 s to 0.86 s (before 0.53 s), one line of 200 MB 0.47 s (before 0.25 s). Printing all 20 million
  with `--tail 99999999` takes 4 s (before 0.8 s).
- Checks: `cargo build`; `cargo clippy --all-targets -- -D warnings`; `cargo fmt --check`;
  `scripts/q run -g heavy -- cargo test`: all exit 0, 100 integration tests, 6 of `scripts/q`, and the unit tests.
- 2026-12-24 (merger): closed. Review verdict: approve with changes; the changes are follow-ups, filed as
  `2026-12-24-cut-line-hides-its-end.md`. What changed: the output of `run` and `wait` is bounded (500
  characters of a line, 25,000 for the whole by default), only the last text of an overwritten line is
  printed, and a log is read in pieces. Rebased onto `main`; conflicts in `docs/architecture.md`,
  `docs/features/log.md` and `docs/features/run.md` resolved by keeping both sides, with the header of
  `main`, without the path of the log. The code prints that path until
  `2026-12-24-notes-of-run-and-submit.md` is done, as the human decided. After the rebase, `cargo build`,
  `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check`, `cargo run -- status` and
  `scripts/q run -g heavy -- cargo test` all exit 0.
