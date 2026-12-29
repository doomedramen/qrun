---
title: Print the text of a line when only a code for the terminal comes after its carriage return
status: in-progress
milestone: 3. Released
priority: P2
area: cli
created: 2026-12-29
raised-by: agent
owner: loop-implementer
branch: 2026-12-29-a-colour-code-after-a-carriage-return-hides-the-line
rejections: 0
---

## Problem

`qrun run -- sh -c 'printf "FAILED x\r\033[0m\n"'` prints a line without `FAILED x`. A terminal still shows the text, because nothing was written over it. The header does not say that something is missing; the saved log has it.

Coloured output about files with Windows line ends looks like this. Found by two hunters, 9 of 9:

- `qrun run -- git diff --color=always` with a CRLF file: the added lines are empty in the report.
- `qrun run -- rg --color=always 'bar.*' FILE` on a CRLF file: the match is an empty line.

`Line::add` in `src/tail.rs` begins a new line for every piece after a `\r` that is not empty, also for one that holds only codes. `docs/features/run.md` promises "only the last text written over it", and here no text was. It takes a program that is told to
colour, since a job has no terminal.

## Acceptance criteria

- [ ] The older text goes only when text comes after the `\r`, or a code that erases the line (`ESC [ K`, `ESC [ 2 K`). `error\r ESC[K` is blank, as on a terminal and as today. GNU `grep --color=always` writes `ESC[K`.
- [ ] A code that is split between two pieces that are read is handled the same.
- [ ] The rules for colours that an overwritten line takes back still hold (`docs/decisions/2026-12-24-an-overwritten-line-takes-back-colours.md`), and memory stays bounded for 100 MB of `\r` progress.
- [ ] Tests for the three cases above, which fail without the change, and a sentence in `docs/features/run.md`, "Output".

## Notes

- Only `src/tail.rs`; no other ticket touches it.

## Log

- 2026-12-29: filed from the bug hunt before the first release (`docs/research/2026-12-29-bug-hunt-before-the-first-release.md`).
