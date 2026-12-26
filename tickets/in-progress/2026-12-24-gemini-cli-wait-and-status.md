---
title: Show Gemini CLI a sign of life while waiting, and the "do not poll" line
status: in-progress
milestone: 3. Released
priority: P2
area: cli
created: 2026-12-24
raised-by: human
owner: loop-implementer
branch: 2026-12-24-gemini-cli-wait-and-status
rejections: 0
---

## Problem

Gemini CLI cancels a command that prints nothing for 5 minutes, and `run` and `wait` are silent until the
job ends. It also runs commands in a pseudo-terminal, so qrun takes it for a person, and a repeated
`status` always prints the full table. The human chose to treat it specially in both cases
(`docs/decisions/2026-12-24-gemini-cli-exceptions.md`).

## Acceptance criteria

The behaviour is decided: "Under Gemini CLI" in `docs/features/run.md` and in `docs/features/status.md`.

- [ ] With `GEMINI_CLI=1`, `run` and `wait` print the line on stderr after every 4 minutes of waiting, in
      its form for a queued and for a running job. What they print on stdout, and the exit code, do not
      change.
- [ ] With `GEMINI_CLI=1`, a repeated `status` at a terminal gives the "do not poll" line.
- [ ] Without the variable, or with another value, nothing changes in either case.
- [ ] Each behaviour has a test that fails on the commit before the change. No test waits for minutes: when
      a line is due is decided in a function that takes the time, and that is unit-tested.
- [ ] Tried in Gemini CLI itself with a wait of more than 5 minutes, if it is installed and signed in on
      this Mac. If not, the log says that it was not tried. Do not install it or sign in.
- [ ] Both docs lose their "To be built in milestone 3" and name the tests under "Works when". The README
      mentions both in one sentence.

## Notes

- `docs/research/2026-12-24-waiting-in-each-harness.md`, parts 3 and 4. Read again whether the 5 minutes and
  the variable still hold: these tools change every few weeks.
- `wait_for` and `status` in `src/cmd.rs`, `repeats` in `src/status_last.rs`. `, N ahead` comes from
  `2026-12-24-notes-of-run-and-submit.md`.
- Colour at a terminal stays as it is; the human was not asked about it.

## Log

- 2026-12-24: filed from the human's answer of the same day.
- 2026-12-26: checked while preparing milestone 3: the functions are where the notes say, and `2026-12-24-notes-of-run-and-submit.md` is done.
