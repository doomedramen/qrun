---
title: Leave folders in the daemon's `jobs/` alone that no daemon made
status: in-progress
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

- [ ] The name of a daemon's folder is defined in one place in `src/jobs.rs`. What writes it (`take_over`) and what reads it (`take_over`, `family_of`, `Running::at`) use that, so that one cannot change without the other.
- [ ] A daemon never makes a folder that the reader does not know. A test reads back each form that the writer can give on macOS and on Linux, also with `unknown` parts and with `.ended`.
- [ ] Every form that an earlier qrun wrote is still taken over. A test has each of them written out.
- [ ] A test with a foreign folder in `jobs/` finds it unchanged after a start of the daemon, and `cancel` still finds the running job beside it. It fails without the change.
- [ ] A daemon that was killed while a job ran is still taken over, on macOS and on Linux: the job is ended before the next one starts.
- [ ] `docs/architecture.md`, "Where data lives", says it, and a new decision overturns the exception in point 3 of `docs/decisions/2026-12-29-only-files-with-a-name-of-qrun-are-deleted.md`.

## Notes

- `Running::at` takes the first folder without `.ended`. Once foreign folders stay, it has to skip them, or `cancel` looks for the job in the wrong one.
- The owner of a folder must not decide: the jobs of another user's daemon could still run.

## Log

- 2026-12-29: filed after the review of `2026-12-29-pruning-deletes-files-that-qrun-did-not-write.md`.
