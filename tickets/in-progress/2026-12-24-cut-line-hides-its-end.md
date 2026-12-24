---
title: Show the start and the end of a cut line, and fix what else the review of the output limit found
status: in-progress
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

- [ ] A line longer than the limit is printed with its start and its end, and between them a note of how
      many characters are missing. The `perl` command above shows `error: E0425`. A test covers it.
- [ ] A decision records how a cut line looks and how much of each end is kept, and
      `docs/features/run.md`, "Output", says so.
- [ ] When reading the log fails after lines were already printed, one line on stderr gives the reason,
      the result line is still printed and the exit code is that of the job. A test covers it.
- [ ] A cut line that leaves a colour or other attribute open does not change how the lines after it or
      the result line look. A test covers it.
- [ ] With the default `--tail`, a report of 60 long lines of emoji stays within the limit in whichever
      unit Claude Code counts, or in both code points and UTF-16 units if that cannot be found out. The
      ticket log says how the unit was found out, `docs/features/run.md` names it, and a test covers it.
- [ ] Ordinary output is printed exactly as before.

## Notes

- `docs/decisions/2026-12-24-limit-on-the-whole-report.md` and point 2 of
  `docs/decisions/2026-12-24-milestone-2-details.md`.

## Log

- 2026-12-24: filed by the merger from the review of `2026-12-24-long-lines-unbounded-output.md`.
