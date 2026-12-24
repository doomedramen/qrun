---
title: Give every job an empty input, so that a job that reads it does not hang the queue
status: open
milestone: 2. Hardened
priority: P1
area: daemon
created: 2026-12-24
raised-by: agent
owner: unassigned
branch:
rejections: 0
blocked-by: 2026-12-24-typed-pueue-client.md
---

## Problem

pueue gives a job a pipe as its input and never closes it. A job that reads its input
waits for ever, and every job behind it in the group waits too. Steps to see it:
`qrun run -- cat < /dev/null` never returns. Nor does `qrun run -- rg -l hello`, because
ripgrep searches its input when it gets no path and the input is a pipe. A program that
asks a question hangs in the same way. No doc says what a job's input is.

## Acceptance criteria

- [ ] `qrun run -- cat` ends at once with exit 0 and no output, whatever the input of the
      `run` itself is.
- [ ] `qrun run -- rg -l WORD`, or a stand-in that reads its input when that is a pipe,
      ends by itself.
- [ ] The command shown by `status` and saved in the result file is the one the user gave,
      dedupe works as before, and a job's exit code is unchanged.
- [ ] `docs/features/run.md` and `README.md` say that a job has an empty input and that
      what is piped into `qrun run` does not reach it.
- [ ] Each behaviour has a test that fails on the commit before the change.

## Notes

- `docs/research/2026-12-24-pueue-faults-that-reach-qrun.md`, part 1. It names a fix that
  was tried: the setting `daemon.shell_command` as
  `[sh, -c, 'exec </dev/null; {{ pueue_command_string }}']`. It would go in `settings` in
  `src/daemon.rs`.

## Log

- 2026-12-24: filed from the research turn on job queues.
