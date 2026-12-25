---
title: Say what may have happened to a job when the queue stays unsavable and the daemon does not come back
status: open
milestone: 2. Hardened
priority: P2
area: queue
created: 2026-12-25
raised-by: agent
owner: unassigned
branch:
rejections: 0
blocked-by: 2026-12-25-refused-removal-is-taken-for-gone.md
---

## Problem

From the review of `2026-12-25-refused-removal-is-taken-for-gone`. All need a queue file that cannot be saved, for
example on a full disk.

1. Reproduced: the daemon starts the refused job, then dies because it cannot save that, and the queue stays
   unsavable, so the restart fails. The command prints `qrun: the daemon is not available: ...`, exit 2. The docs
   promise `the job may have run ...`, exit 125. On a disk that stays full this is the likely form of the
   uncertain case. (`queue` and `retry` in `src/cmd.rs`; `docs/features/daemon.md`, "When the queue cannot be
   saved"; point 5 of the decision record `2026-12-25-not-queued-only-when-certain.md`.)
2. By reading: if the daemon starts the job and dies before it answers `add`, the job is queued again. If that
   second `add` is refused, `not queued` is false. The decision record admits the double start under "Left".
3. Seen: a refused creation of a group prints `qrun: Failed to save state...`, exit 125, without the documented
   `not queued:`.

## Acceptance criteria

- [ ] When the daemon cannot be started again after a refusal, the command says that the job may have run, exit
      125, in the documented words.
- [ ] After a daemon that died before it answered `add`, a second refusal is not called `not queued`.
- [ ] A refused group creation says `not queued: ...`.
- [ ] A test for 1 and 3 that does not depend on timing and fails on the commit before the change; for 2 a test
      if the daemon can be made to die at that moment, else the log says how it was checked.
- [ ] `docs/features/daemon.md` and the decision record agree with the code.

## Log

- 2026-12-25: filed from the review of `2026-12-25-refused-removal-is-taken-for-gone`.
