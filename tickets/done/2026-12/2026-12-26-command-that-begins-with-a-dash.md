---
title: Do not let the shell read a command that begins with a dash as its own options
status: done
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

- [x] A command that begins with `-` is run as a command of that name: one line, `-g: command not found` or what the shell says, exit
      127. Every other command runs as before.
- [x] A test that failed before, on macOS and Linux.
- [x] The `/bin/sh` of macOS and `dash` are both checked.

## Notes

`exec /bin/sh -c -- "$1"` did it with `/bin/sh`, `bash`, `dash` and `zsh` on macOS, called directly. Not tried inside the daemon, nor
with the `/bin/sh` of a Linux image such as busybox. Refusing such a command before it is queued would help an agent sooner, but
is a new rule that no doc calls for.

## Log

- 2026-12-26: filed from the research turn on using qrun as an agent.
- 2026-12-26: `shell_command` in `src/jobs.rs` puts `--` before a command that begins with `-` or `+` (a shell reads `+x` as options
  too, which the ticket did not name). Not before every command, as the notes had it: `ps` would show
  `/bin/sh -c -- ...`, and `a_job_does_not_notice_that_it_is_recorded` compares that with what pueue does by itself.
  - `a_command_that_begins_with_a_dash_is_a_command` (new) failed before the change on macOS: exit 2 and the usage of the shell.
    It also runs programs named `-c`, `--` and `+x` with their arguments.
  - By hand, as jobs of a daemon of its own: `-g gpu true`, `+x`, `- a`, `-- a` each gave one line and exit 127 with `/bin/sh` of macOS
    (`/bin/sh: -g: command not found`), dash (`ubuntu:24.04`, `/bin/sh: 1: -g: not found`) and busybox 1.38.0 of Alpine as the
    `/bin/sh` of `ubuntu:24.04` (`/bin/sh: line 0: -g: not found`). `echo hi`, `A=1 sh -c ...`, exit codes 3, 4 and 5 and an
    unknown program came out as they should, and the command line of an ordinary job was `/bin/sh -c LINE`, without `--`.
- 2026-12-26: checks, all on the code of 52f795b. macOS: `scripts/q run -g heavy -- cargo test`, task 676, exit 0 (108 unit, 220 integration,
  2 docs, 4 q). Linux (`qrun-linux`, where `/bin/sh` is dash): `scripts/q run -g heavy -- orb -m qrun-linux bash -lc 'cd ~/dsh && cargo test'`,
  task 677, exit 0 (107, 218, 2, 4). `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check` pass.
- 2026-12-26: closed. Review approved without follow-ups. A command that begins with `-` or `+` is now run as a command. Checked by
  the merger on the branch as landed: `cargo build`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check` and
  `cargo test --no-run` exit 0; `scripts/q run -g heavy -- cargo test`, task 688, exit 0 (220 integration tests). Commits dd6843a,
  f96247d, ffbd697.
