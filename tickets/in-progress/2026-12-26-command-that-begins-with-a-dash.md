---
title: Do not let the shell read a command that begins with a dash as its own options
status: in-progress
milestone: 2. Hardened
priority: P3
area: queue
created: 2026-12-26
raised-by: agent
owner: loop-implementer
branch: 2026-12-26-command-that-begins-with-a-dash
rejections: 0
---

## Problem

`qrun run -- -g gpu true`, with the option on the wrong side of `--`, is queued, waits for its turn and prints 24 lines of
usage of `/bin/sh`, exit 2 (macOS). `shell_command` in `src/jobs.rs` ends with `exec /bin/sh -c "$1"`, and a shell reads a line
that begins with `-` as more options. `docs/features/run.md`, "Behaviour", 2, says that arguments arrive as written.

Evidence: `docs/research/2026-12-26-a-day-with-only-the-readme.md`, part 3.

## Acceptance criteria

- [ ] A command that begins with `-` is run as a command of that name: one line, `-g: command not found` or what the shell says, exit
      127. Every other command runs as before.
- [ ] A test that failed before, on macOS and Linux.
- [ ] The `/bin/sh` of macOS and `dash` are both checked.

## Notes

`exec /bin/sh -c -- "$1"` did it with `/bin/sh`, `bash`, `dash` and `zsh` on macOS, called directly. Not tried inside the daemon, nor
with the `/bin/sh` of a Linux image such as busybox. Refusing such a command before it is queued would help an agent sooner, but
is a new rule that no doc calls for.

## Log

- 2026-12-26: filed from the research turn on using qrun as an agent.
