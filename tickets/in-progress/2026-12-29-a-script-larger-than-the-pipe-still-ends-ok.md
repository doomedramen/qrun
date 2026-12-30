---
title: Refuse a script on standard input that is larger than the pipe
status: in-progress
milestone: 3. Released
priority: P3
area: cli
created: 2026-12-29
raised-by: agent
owner: loop-implementer
branch: 2026-12-29-a-script-larger-than-the-pipe-still-ends-ok
rejections: 0
---

## Problem

`run` and `submit` refuse input that is whole: a file, or a pipe or socket with data whose writer is gone. A script larger than the pipe holds (64 KiB on Linux) keeps
its writer, which waits until somebody reads. So `cat big | qrun run -- bash -s`, and in dash also a here-document of that size (`bash -s <<E` with 200 KB), are
queued and end with `ok (exit 0)` for a script that never ran, with only the extra line on stderr. The review of
`2026-12-29-a-script-on-standard-input-never-runs.md` tried both; `cat big` did it 3 times of 3.

A pipe that is full when qrun looks could be refused as well.

## Check first

A pipe with data and a living writer is not refused because some harnesses keep one shell and write each command to its input, with a line behind it that prints a mark
([decision](../../docs/decisions/2026-12-29-a-script-on-standard-input-is-refused.md)). Such a pipe can be full too, and a refusal there would break a call that is right:

- one tool call with a long text behind the call of qrun, such as `qrun run -- make` and then `cat > file <<'E'` with more than the pipe holds: all of it is written at once,
  and the shell has read only as far as the line with qrun;
- many commands that the harness has written ahead, without waiting for the mark of each.

Find out whether harnesses that do this are in use (Anthropic's sample code for the bash tool, LangChain's `ShellToolMiddleware`), and whether such a call is likely enough to
matter. If it is, the extra line stays the answer, and this ticket is closed with that reason.

## Acceptance criteria

- [ ] The question above is answered in the log, with what was read or tried.
- [ ] If it is built: `run` and `submit` with a full pipe on standard input queue nothing and end with 125 and the line that is there already, on macOS and Linux, for `cat big |` and for a large
      here-document in dash. A pipe with data that is not full, with a living writer, is queued as before.
- [ ] Tests for both, and [run](../../docs/features/run.md) ("Standard input"), [using](../../docs/using.md) and a decision record say it.

## Notes

- `look` in `src/input.rs`. `FIONREAD` tells how much waits; `F_GETPIPE_SZ` tells the size of a pipe on Linux only. On macOS a pipe grows with use, and a socket has a buffer of its own.
- A writer that writes in blocks can leave the pipe a little less than full and wait all the same.

## Log

- 2026-12-29: filed from the review of `2026-12-29-a-script-on-standard-input-never-runs.md`.
