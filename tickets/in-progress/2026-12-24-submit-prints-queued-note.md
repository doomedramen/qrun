---
title: Make submit print the queued note on stderr
status: in-progress
milestone: 1. Agreed behaviour
priority: P2
area: cli
created: 2026-12-24
raised-by: agent
owner: loop-implementer
branch: 2026-12-24-submit-prints-queued-note
rejections: 0
blocked-by: 2026-12-24-built-in-daemon.md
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
- [ ] An error from the daemon never shows pueue's own number. Today, when the daemon refuses a removal, `qrun cancel 91` prints `qrun: The command failed for tasks: 1` (`exchange` in `src/pueue.rs`, passed on by `stop` in `src/cmd.rs`). The message names qrun's id.
- [ ] A task that was added with a `pueue` client, not by qrun, cannot share an id with a job of qrun. Today one without a label goes by its pueue id, and one labelled `90 nightly` shared id 90 with a live job. Only a label with qrun's own mark gives an id. If keeping the others apart takes more than a few lines, `docs/architecture.md` ("Task identity") names the exception instead.
- [ ] A test covers `newest_log_file` choosing the newest of several saved results with one id, which `docs/features/log.md` promises for files from an older qrun. Two hand-written results are enough.

## Notes

`cmd::submit` and `note_queued` in `src/cmd.rs`.

## Log

- 2026-12-24: filed.
- 2026-12-24: three criteria added (pueue's number in daemon errors, ids of tasks added with a `pueue` client, a test for `newest_log_file`), from the review of `2026-12-24-id-names-another-job`.
