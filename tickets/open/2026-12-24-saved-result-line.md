---
title: Print which task a saved result belongs to in wait and log
status: open
milestone: 1. Agreed behaviour
priority: P1
area: logs
created: 2026-12-24
raised-by: agent
owner: unassigned
branch:
rejections: 0
blocked-by: 2026-12-24-report-cancelled-queued-task.md
---

## Problem

pueue reuses task ids. `wait ID` and `log ID` on an id that is no longer in pueue
answer from the newest saved result for that id, which may be an older, unrelated
task. Nothing in the output shows which task it was. `docs/features/log.md` ("Which
task") requires one extra line.

## Acceptance criteria

- [ ] `wait ID` answering from a saved result prints, first on stdout,
      `qrun: saved result of task ID, created YYYY-MM-DD HH:MM:SS: COMMAND`, with the
      creation time in local time and the command cut as `status` cuts it; newlines in
      the command are shown as spaces.
- [ ] `log ID --print` prints the same line first on stdout. `log ID` without
      `--print` prints it on stderr and only the path on stdout.
- [ ] `run`, and a `wait` that blocked until the task finished, do not print the line,
      also when they read the saved file.
- [ ] A `.log` whose `.json` is missing or unreadable: `log` gives the path without
      the line; `wait` answers `task ID is gone`, exit 125.
- [ ] The name of a saved result (`.log` and `.json`) is unique, for example by using
      milliseconds, so that a later task with a reused id never overwrites an earlier
      one's files, also when both fall in the same second.
- [ ] `saved_result` in `src/cmd.rs` compares the `created_at` in the `.json`, so a
      waiter never reports the result of another job that had the same id.
- [ ] Tests cover each criterion; each fails on the commit before the change.
- [ ] `README.md` mentions the line where it describes `wait` on a collected task; the
      "Not yet built" note is removed from `docs/features/log.md`.

## Notes

`docs/features/log.md`, `docs/features/submit-wait.md`. Blocked by the cancel ticket
because both change `saved_result` and `read_meta` in `src/cmd.rs`.

## Log

- 2026-12-24: filed.
- 2026-12-24: from the review of `2026-12-24-typed-pueue-client.md`, raised to P1
  (correctness, older than that branch; edge case 10 in
  `docs/research/2026-12-24-spec-research.md`). Saved files are named by whole second plus
  id, and ids are reused, so a later task overwrites an earlier one's `.log` and `.json`:
  six short `qrun run` in a row left only 3 results. From reading only: `saved_result`
  never compares `created_at`, so a second waiter could report another job's result.
