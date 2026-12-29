---
title: On a full disk, give a finished job's result and say what is wrong
status: in-progress
milestone: 3. Released
priority: P2
area: logs
created: 2026-12-29
raised-by: agent
owner: loop-implementer
branch: 2026-12-29-a-full-disk-hides-the-result-of-a-job
rejections: 0
---

## Problem

When a job is collected, `save_output` in `src/cmd.rs` copies its output from the daemon's folder to `logs/`. So the output needs its size twice. A job that printed 12 MB and passed, on a disk with 19 MB free:

```
qrun: queued task 0 in group heavy
qrun: cannot write .../logs/...-0.log: No space left on device (os error 28)          (exit 125)
```

- It reads like a job that did not run, so an agent runs it again. That it ended, how, and that the result can still be had is not said.
- `wait 0`, `log 0` and `cancel 0` fail for the same reason, and `status` says `queue empty`. The output stays in the daemon's folder, which no message names. If this output filled the disk, qrun cannot free it.
- The same comes if `logs/` cannot be written to.

3 of 3 disk images (`hdiutil create -size 20m -fs APFS -volname t t.dmg`, attached with `-owners on`, `QRUN_HOME` on it, then `qrun run -- sh -c 'yes 0123456789 | head -c 12000000'`).

A second line on a full disk misleads as well: `qrun: not queued: Failed to save state. This is a bug: Failed to write temp file while saving state.` It names neither the disk nor a place, and a stranger reports a bug.
The text is pueue's; `not_queued` in `src/cmd.rs` passes it on.

P2 and not P1, although a job that passed ends with 125 here: `docs/features/daemon.md`, "When the queue cannot be saved", documents that, 125 is qrun's own error, and the result is kept.

## Acceptance criteria

- [ ] Where `logs/` is on the same file system as the daemon's folder, a finished job is collected without room for a second copy.
- [ ] If the log still cannot be saved, `run` and `wait` print one line that says that the job has ended and with which exit code, why the log is not saved, where the output is, and that `qrun wait ID` works once there is room.
- [ ] It is decided, with a record, whether `run` and `wait` then end with the job's own exit code, as "Wrong exit code" in `docs/goals.md` asks, with the report printed from the daemon's file, or still with 125. `docs/features/daemon.md` follows it.
- [ ] A refusal because the queue cannot be saved says that the daemon cannot write to its folder, names it, and asks whether the disk is full. It does not say "This is a bug".
- [ ] A saved log still does not change after it was saved, also if something that the job has detached goes on writing. A test shows it.
- [ ] Tests for a `logs/` that cannot be written to, and for collecting without a copy.

## Notes

- A hard link needs no room, but it is the same file: what a detached process (`setsid`) writes later would show up in the saved log. A clone does not have this, and `std::fs::copy` makes one on APFS, not on ext4 (by reading only). `save_output`
  copies with `io::copy`, which makes none.
- The copy that `log` makes of a job that still runs has to stay a copy.
- Same functions as `2026-12-29-a-run-that-gives-up-does-not-say-that-its-job-goes-on.md` (`wait_for`). `2026-12-29-pruning-deletes-files-that-qrun-did-not-write.md` is beside it in the file.

## Log

- 2026-12-29: filed from the bug hunt before the first release (`docs/research/2026-12-29-bug-hunt-before-the-first-release.md`).
