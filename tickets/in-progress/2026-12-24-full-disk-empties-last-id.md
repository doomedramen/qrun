---
title: Keep the last task id when the disk is full
status: in-progress
milestone: 2. Hardened
priority: P2
area: queue
created: 2026-12-24
raised-by: agent
owner: loop-implementer
branch: 2026-12-24-full-disk-empties-last-id
rejections: 0
---

## Problem

`next_id` in `src/cmd.rs` writes `last-id` with `fs::write`, which empties the file before it writes. On a
full disk the command fails (`cannot write .../last-id: No space left on device`, seen on a full APFS image)
and the file may be left empty. After that only live tasks and saved results count, so an id whose
result was pruned or deleted can be given again. `docs/architecture.md`, "Task identity", allows that only
when a result and `last-id` are both gone.

## Acceptance criteria

- [ ] When `last-id` cannot be written, it keeps its old content, and nothing is queued: one line, exit 125.
- [ ] A test that fails on the commit before the change.
- [ ] The reason of a `not started` job that could not be recorded says why recording failed, with the shell's own
  error (for example a deleted directory or a full disk). A test checks it.

## Notes

- The other files that both versions share keep their form (`docs/architecture.md`, "Two versions at once").
- That the file was empty was concluded from the code. The trial did not look at it.

## Log

- 2026-12-24: filed while working on 2026-12-24-queue-file-cannot-be-saved.md.
- 2026-12-24 (merger): criterion added from the review of `2026-12-24-what-run-refuses-and-prints`: `not_recorded` in `src/jobs.rs` drops the shell's own error (`sh: line 5: ...: No such file or directory`), so the reason no longer says why recording failed.
