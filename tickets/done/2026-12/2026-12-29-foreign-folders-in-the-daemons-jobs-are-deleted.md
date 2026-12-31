---
title: Leave folders in the daemon's `jobs/` alone that no daemon made
status: done
milestone: 3. Released
priority: P3
area: daemon
created: 2026-12-29
raised-by: agent
owner: loop-implementer
branch: 2026-12-29-a-script-larger-than-the-pipe-still-ends-ok
rejections: 0
blocked-by: 2026-12-29-hidden-proc-lets-a-cancelled-job-go-on.md
---

## Problem

Each time a daemon starts, `take_over` in `src/jobs.rs` renames every folder in `jobs/` of the daemon's directory (`$QRUN_HOME/daemon/jobs/`), whatever its name, and deletes it with all that is in it. Whoever points `QRUN_HOME` at a
project that has a `daemon/jobs/` of its own loses the folders in it, without a word:

```
mkdir -p proj/daemon/jobs/parser; echo mine >proj/daemon/jobs/parser/main.rs
QRUN_HOME=$PWD/proj qrun run -- true; ls proj/daemon/jobs      # parser is gone
```

P3: such a project is rare, and a wrong repair is worse than the fault. A daemon that does not know the folder of the one before leaves that one's jobs running and starts its own beside them.

That happened in the first try, on the branch of `2026-12-29-pruning-deletes-files-that-qrun-did-not-write.md` (commit 1bcc19e, taken out again after the review). It knew only `BOOT.FAMILY.PID`, while
`2026-12-29-hidden-proc-lets-a-cancelled-job-go-on.md` writes `BOOT.FAMILY.SPACE.PID` on Linux. The two merged cleanly, and no test noticed.

## Acceptance criteria

- [x] The name of a daemon's folder is defined in one place in `src/jobs.rs`. What writes it (`take_over`) and what reads it (`take_over`, `family_of`, `Running::at`) use that, so that one cannot change without the other.
- [x] A daemon never makes a folder that the reader does not know. A test reads back each form that the writer can give on macOS and on Linux, also with `unknown` parts and with `.ended`.
- [x] Every form that an earlier qrun wrote is still taken over. A test has each of them written out.
- [x] A test with a foreign folder in `jobs/` finds it unchanged after a start of the daemon, and `cancel` still finds the running job beside it. It fails without the change.
- [x] A daemon that was killed while a job ran is still taken over, on macOS and on Linux: the job is ended before the next one starts.
- [x] `docs/architecture.md`, "Where data lives", says it, and a new decision overturns the exception in point 3 of `docs/decisions/2026-12-29-only-files-with-a-name-of-qrun-are-deleted.md`.

## Notes

- `Running::at` takes the first folder without `.ended`. Once foreign folders stay, it has to skip them, or `cancel` looks for the job in the wrong one.
- The owner of a folder must not decide: the jobs of another user's daemon could still run.

## Log

- 2026-12-29: filed after the review of `2026-12-29-pruning-deletes-files-that-qrun-did-not-write.md`.
- 2026-12-30, implementer: `DirName` in `src/jobs.rs` writes and reads the name, and `take_over`, `family_of`, `Left::read` and `Running::at` use it; `Marks` is gone. A name counts only if it reads back
  as exactly the same text. A mark of the boot or the namespace that the reader would not know counts as not known when the daemon starts, so it cannot get into a name. The forms of earlier versions come
  from the history of `src/jobs.rs`: `BOOT.FAMILY.PID` (188ef06, where Linux could leave out the UUID), with `unknown` parts (9f710a2), `BOOT.FAMILY.SPACE.PID` (8fa00fa).
  Tests: `a_daemon_knows_every_name_that_a_daemon_can_give` has each form of both systems written out, with `.ended`, and reads back what this system gives;
  `a_name_that_no_daemon_gives_is_somebody_elses`; `folders_of_somebody_else_stay_beside_that_of_a_dead_daemon` has 21 foreign folders beside that of a daemon that was killed with a job: they stay, the job is ended before the next one starts, and `cancel` finds all of the next one.
  Shown to fail: with the old `src/jobs.rs` the foreign file is gone; with a `current` that takes the first folder of any name, `cancel` leaves the job's processes; without the form with `SPACE` in the reader, the first unit test fails.
  `a_group_that_may_be_a_job_is_named_with_what_to_do` made a name on Linux that no qrun gives, and now changes only the family. The checks are in the log of
  `2026-12-29-a-script-larger-than-the-pipe-still-ends-ok.md`.
- 2026-12-31: closed by the merger. A full pipe on standard input stays accepted, with the reason in a decision; only folders with a name of a daemon are taken over in `jobs/`; the installer names the files zsh reads with `ZDOTDIR`. Stack checked at 1e0c3b9: macOS 539 and Linux 547 passed, 0 failed. Review: approved.
