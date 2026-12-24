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

- [ ] What `run` and `wait` print has an upper limit in size for a given `--tail`, stated in
      `docs/features/run.md`, whatever the job prints.
- [ ] A line that is cut says so, in a few characters, and the header then names the full log, as
      it does when lines are left out.
- [ ] Of a line that was overwritten with `\r`, only what a terminal would still show is printed.
      A line that ends in `\r\n` is printed whole.
- [ ] Ordinary output (60 lines of up to 200 characters) is printed exactly as before.
- [ ] The saved log and `log --print` still hold the exact bytes.
- [ ] Each behaviour has a test that fails on the commit before the change.

## Notes

- `docs/research/2026-12-24-use-it-as-an-agent.md`, part 2.
- `report` in `src/cmd.rs`, `tail_lines` in `src/fmt.rs`. Cut at a character, not inside one.
- The limit is not in the docs yet. Choose it with the decision procedure and record it.

## Log

- 2026-12-24: filed from the research turn on using qrun as an agent.
