---
title: Do not lose the end of a colour in a line that was overwritten
status: done
milestone: 2. Hardened
priority: P3
area: cli
created: 2026-12-24
raised-by: agent
owner: loop-implementer
branch: 2026-12-24-overwritten-line-loses-its-reset
rejections: 0
---

## Problem

Of a line that was overwritten with `\r` only the last text is printed (`Line::add` in `src/tail.rs`). A code that
ended a colour in the part before it is lost, so at a terminal the lines after it and the result line keep the
colour: `printf '\033[31mred\n\033[0m10%%\r20%%\nplain\n'`. For a line longer than 500 characters this is solved
([decision](../../docs/decisions/2026-12-24-what-a-report-leaves-out.md)). Found by reading, while working on
`2026-12-24-what-run-refuses-and-prints.md`.

## Acceptance criteria

- [x] After an overwritten line whose lost part had codes, a colour that a printed line had begun does not stay
      on. A test checks it, and `docs/features/run.md` matches.
- [x] `docs/features/log.md` and the decision on what a report leaves out also name the second silent loss: a
      message that empties the log and is as long as what was lost, or longer.

## Notes

- `Line` knows only in a cut line that codes were left out (`reset`).

## Log

- 2026-12-24: filed.
- 2026-12-24 (merger): criterion added from the review of `2026-12-24-what-run-refuses-and-prints`. The two docs name
  only "prints nothing after that" as a silent loss. `seq 2; echo a-much-longer-line-than-that > /dev/stderr;
  echo last` prints `a-mulast` / `nger-line-than-that` with no warning.
- 2026-12-24 (implementer): the criterion for the docs was only in the log, so it is added above. If the overwritten
  text had codes and a printed line before it too, `Line` prints the reset before its last text, not at the end, so
  that the last text's own codes count
  ([decision](../../docs/decisions/2026-12-24-an-overwritten-line-takes-back-colours.md)). `run.md`, `log.md` and the
  decision on what a report leaves out are updated.
  Evidence: the new unit test `an_overwritten_line_takes_back_what_a_line_before_it_has_set` fails with the reset
  switched off (`["\e[31mred", "20%", ...]`) and passes with it (task 315, `tail::` tests, 10 passed).
  `scripts/q run -g heavy -- cargo test`: 76, 148 and 4 passed, 0 failed (task 319), on `main` at 7f1e08d.
  After that the branch was rebased onto a newer `main`, which touches none of its source files; there `cargo build`,
  `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check` pass, and the suite was not run again.
  The example with `/dev/stderr` is the one of the review above; it was not run again on Linux.
- 2026-12-25 (merger): merged. `Line` in `src/tail.rs` takes back a colour before the last text of an overwritten line,
  with `run.md`, `log.md` and the decisions to match. Review verdict: approved. After the rebase onto `main`:
  `cargo build`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check`, `cargo run -- status` exit 0;
  `scripts/q run -g heavy -- cargo test` (task 333) exit 0.
