---
title: On a full disk, give a finished job's result and say what is wrong
status: done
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

- [x] Where `logs/` is on the same file system as the daemon's folder, a finished job is collected without room for a second copy.
- [x] If the log still cannot be saved, `run` and `wait` print one line that says that the job has ended and with which exit code, why the log is not saved, where the output is, and that `qrun wait ID` works once there is room.
- [x] It is decided, with a record, whether `run` and `wait` then end with the job's own exit code, as "Wrong exit code" in `docs/goals.md` asks, with the report printed from the daemon's file, or still with 125. `docs/features/daemon.md` follows it.
- [x] A refusal because the queue cannot be saved says that the daemon cannot write to its folder, names it, and asks whether the disk is full. It does not say "This is a bug".
- [x] A saved log still does not change after it was saved, also if something that the job has detached goes on writing. A test shows it.
- [x] Tests for a `logs/` that cannot be written to, and for collecting without a copy.

## Notes

- A hard link needs no room, but it is the same file: what a detached process (`setsid`) writes later would show up in the saved log. A clone does not have this, and `std::fs::copy` makes one on APFS, not on ext4 (by reading only). `save_output`
  copies with `io::copy`, which makes none.
- The copy that `log` makes of a job that still runs has to stay a copy.
- Same functions as `2026-12-29-a-run-that-gives-up-does-not-say-that-its-job-goes-on.md` (`wait_for`). `2026-12-29-pruning-deletes-files-that-qrun-did-not-write.md` is beside it in the file.

## Log

- 2026-12-29: filed from the bug hunt before the first release (`docs/research/2026-12-29-bug-hunt-before-the-first-release.md`).
- 2026-12-29 (implementer): built on `2026-12-29-a-slow-start-of-any-program-silences-the-daemon` (4b7dddb).
  - **Decided** ([record](../../docs/decisions/2026-12-29-a-log-that-cannot-be-saved-hides-no-result.md)): `run` and `wait` end with the job's own
    exit code and print the report from the daemon's file; the line about the log comes first, on stderr. `log` and `cancel` print that line, exit 125.
  - `save_output` in `src/cmd.rs`: on macOS the log is a clone, on Linux the daemon's file is moved if nobody can write to it any more (a read lease
    says so), else a copy as before. `finalize` returns `Finished` with `unsaved` in place of an error, so these cases no longer come out of `wait_for` as
    errors: `a-run-that-gives-up-does-not-say-that-its-job-goes-on` has only the lost daemon left there. `refusal` and `Error::daemon` in `src/pueue.rs`: the words for a full disk.
  - **By hand, macOS**, APFS image of 20 MB. 12 MB of output with 19 MB free: `ok (exit 0)`, 7.9 MB free after it. An output that fills the disk: pueue's
    daemon ends, as documented, so every command ends with 2; the line now names the folder to delete the output from, and after that `qrun wait 1` gave
    `failed (exit 3)`, the job's own code. Emptying the file instead freed nothing there, 3 of 3 times, so the lines say "delete".
  - **By hand, Linux 7.3**, tmpfs of 20 MB, in a user namespace: the same 12 MB pass; an output that fills the disk is collected with its own code (exit 3); with the disk filled
    after the job had ended, `wait` gave exit 4 with the line, twice, and `submit` said `not queued: the daemon cannot write to .../daemon (is the disk full?)`.
  - **kill -9** of `wait` at 80 random moments on Linux, then two `wait` at once: each got the code and the whole log, 80 of 80. Only the steps before
    and after were hit, so `a_log_whose_result_was_not_saved_yet_is_not_lost` stops qrun exactly between the two (the result file is a named pipe) and kills it there.
  - **The tests fail without the change**: always copying, a hard link, a move without the lease (Linux), no new time, no new mode, pueue's words, and an error in place of the
    result each made at least one of them fail.
  - Not tried: ext4 itself (it needs root to mount; tmpfs has no clones either, and the lease does not depend on the file system), HFS+, a disk that is full by quota.
- 2026-12-29 (implementer): the checks, all before the last rebase unless it says otherwise.
  - Full suite, first run: Linux 1 failed, macOS 2 failed and stopped by `gtimeout 600` in `tests/q.rs` at a load of up to 350. One failure was a new unit test here that took the
    default folder of the daemon to end with `/daemon`; it is corrected. That is the reason for the second run.
  - Second run, `cargo test --no-fail-fast` through the queue: Linux all passed (156 unit, 288 integration and the others). macOS exit 101: all 283 integration tests and the others
    passed, 2 of 161 unit tests failed, neither in code of this ticket: `a_pipe_is_whole_only_once_its_writer_is_gone` and `what_was_ended_at_the_last_moment_is_not_said_to_stay`.
  - The first of them fails without this change too: 8 of 8 runs of the unit tests of the old base (4b7dddb). The second one did not fail there, 0 of 8.
  - Rebased onto `main` (82822cc) with no conflict. On macOS after that: `cargo build`, `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check` pass, `cargo test --lib` 178 passed
    (9 of 9 runs, so neither of the two failed), `--test docs` 5 passed, and 19 integration tests about saving and logs passed. The full suites were not run again on this base, and nothing was run on Linux.
  - Limits of the first criterion, also in `docs/features/log.md`: on HFS+, and on Linux while something that the job has detached has the output open, a copy is still made.
- 2026-12-29, closed by the merger: a finished job's result is given also when its log cannot be saved, without room for a second copy where possible, and a full disk is named. Review: approved. On top of the stack of two branches: `cargo build`, `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check` exit 0; `gtimeout 600 cargo test --no-fail-fast` on macOS 490 passed, 0 failed (task 1460); on Linux clippy exit 0 and `timeout 600 cargo test --no-fail-fast` 495 passed, 0 failed (task 1461).
