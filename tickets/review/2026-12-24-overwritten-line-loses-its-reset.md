---
title: Do not lose the end of a colour in a line that was overwritten
status: review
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

- [ ] After an overwritten line whose lost part had codes, a colour that a printed line had begun does not stay
      on. A test checks it, and `docs/features/run.md` matches.
- [ ] `docs/features/log.md` and the decision on what a report leaves out also name the second silent loss: a
      message that empties the log and is as long as what was lost, or longer.

## Notes

- `Line` knows only in a cut line that codes were left out (`reset`).

## Log

- 2026-12-24: filed.
- 2026-12-24 (merger): criterion added from the review of `2026-12-24-what-run-refuses-and-prints`. The two docs name
  only "prints nothing after that" as a silent loss. `seq 2; echo a-much-longer-line-than-that > /dev/stderr;
  echo last` prints `a-mulast` / `nger-line-than-that` with no warning.
