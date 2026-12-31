---
title: Refuse a shell without a script when input waits, also while the writer lives
status: open
milestone: 4. After the release
priority: P3
area: cli
created: 2026-12-31
raised-by: agent
owner: unassigned
branch:
rejections: 0
---

## Problem

`run` and `submit` refuse input only if all of it is there and its writer is gone ([run](../../docs/features/run.md), "Standard input"). So a shell that is to read its script from there is
queued without it, and ends with `ok (exit 0)` for a script that never ran, as soon as the writer is still there. The review of `2026-12-29-a-script-larger-than-the-pipe-still-ends-ok.md` showed both cases:

- a persistent shell, as harnesses keep one, that is fed `qrun run -- bash -s` and a line that prints a mark: `ok (exit 0)`;
- `cat s | qrun run -- bash -s`: exit 125 for a script of up to 65536 bytes, exit 0 from 65537 on.

What waits in the pipe cannot tell such a call from a right one ([decision](../../docs/decisions/2026-12-30-a-full-pipe-is-no-reason-to-refuse.md)), but the command can: a shell without a script or with `-s` does nothing
without input. If data waits, it can be refused whether the writer lives or not. `qrun run -- make` with the next lines of a harness behind it stays allowed.

## Acceptance criteria

- [ ] `run` and `submit` of a shell that would read its script from its input (`bash`, `sh`, `dash`, `zsh`, with a path or not, without a script or with `-s`) queue nothing and end with 125 and the line that is
      there already, if data waits and the writer lives. On macOS and Linux, for both examples above.
- [ ] With an empty input, `</dev/null` or a terminal, the same commands are queued as before. So are `bash -c ...`, `bash script.sh` and every other command, whatever waits. No command waits longer than now.
- [ ] Options that cannot be told for sure count as a shell with a script: the job is queued, with the line on stderr as today.
- [ ] Tests for these, each shown to fail without the change where it asks for something new. `docs/features/run.md`, `docs/using.md` and a decision record say it, also what it does not see: `timeout 600 bash -s`, `env bash -s`.

## Notes

- `look` in `src/input.rs` gives `Fed` for data with a living writer; `src/cmd.rs` decides what to do with it, and knows the command.

## Log

- 2026-12-31: filed from the review of `2026-12-29-a-script-larger-than-the-pipe-still-ends-ok.md`.
