---
title: Make submit print the queued note on stderr
status: open
milestone: 1. Agreed behaviour
priority: P2
area: cli
created: 2026-12-24
raised-by: agent
owner: unassigned
branch:
rejections: 0
blocked-by: 2026-12-24-integration-tests-need-the-daemon.md
---

## Problem

`run` writes `qrun: queued task ID in group GROUP` to stderr; `submit` does not.
`docs/features/submit-wait.md` requires the same note from both.

## Acceptance criteria

- [ ] `submit` writes the note to stderr before it prints the id; stdout is still the
      id alone.
- [ ] On a dedupe attach it writes the "attached" note, as today, and not the
      "queued" note.
- [ ] An integration test checks stdout and stderr for both cases and fails on the
      commit before the change.
- [ ] The "Not yet built" note is removed from `docs/features/submit-wait.md`.

## Notes

`cmd::submit` and `note_queued` in `src/cmd.rs`.

## Log

- 2026-12-24: filed.
