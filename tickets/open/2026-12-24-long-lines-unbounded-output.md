---
title: Bound the size of the printed output, not only its number of lines
status: open
milestone: 2. Hardened
priority: P1
area: cli
created: 2026-12-24
raised-by: agent
owner: unassigned
branch:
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

- [ ] `run` and `wait` print at most 500 characters of a line, then ` [N more characters]`, and the
      header names the full log. A character is never cut in two.
- [ ] Of a line that was overwritten with `\r`, only the last text written is printed. A line that ends
      in `\r\n` is printed whole.
- [ ] Ordinary output (60 lines of up to 200 characters) is printed exactly as before.
- [ ] The saved log and `log --print` still hold the exact bytes.
- [ ] `run`, `wait` and `log --print` do not hold the whole log in memory. The test of the 500
      characters covers a line that is longer than the buffer.
- [ ] Each behaviour has a test that fails on the commit before the change.

## Notes

- `docs/research/2026-12-24-use-it-as-an-agent.md`, part 2.
- `report` in `src/cmd.rs`, `tail_lines` in `src/fmt.rs`. Cut at a character, not inside one.
- `report` reads the whole file, turns it into text and copies its lines: edge case 9 of
  `docs/research/2026-12-24-spec-research.md`.

## Log

- 2026-12-24: filed from the research turn on using qrun as an agent.
- 2026-12-24: plan of milestone 2: the limit decided; memory added, because it is the same function.
