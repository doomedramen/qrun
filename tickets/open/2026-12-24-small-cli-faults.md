---
title: Fix small faults an agent meets on the command line
status: open
milestone: 2. Hardened
priority: P2
area: cli
created: 2026-12-24
raised-by: agent
owner: unassigned
branch:
rejections: 0
---

## Problem

Found by using every command as an agent would. Each is small; together they are one sitting.

1. A usage error (`qrun run cargo test` without `--`, an unknown option, `qrun wait abc`) exits 2.
   The README says errors of qrun itself exit 125, and that 2 means the daemon cannot be started or
   reached.
2. With `QRUN_GROUP` set but empty, or with `-g ''`, a job goes to a group with no name and runs
   beside the jobs in `heavy`.
3. A command with newlines takes several lines in the `status` table.
4. `ran` is up to 0.3 seconds too long, because pueue looks for finished jobs every 300 ms. The docs
   call it the job's run time.
5. A job that was ended by any signal is reported as `killed (exit 137)`. No doc says so, and an agent
   takes a segfault for a cancel.

## Acceptance criteria

- [ ] A usage error exits 125. `--help` and `--version` still exit 0.
- [ ] An empty `QRUN_GROUP` counts as not set. `-g ''` is an error of one line, exit 125.
- [ ] The `status` table has one line for each task, each newline of a command shown as a space, as
      in the "saved result" line. `--json` is unchanged.
- [ ] `docs/features/run.md` says how exact `ran` is, and what `killed (exit 137)` can mean.
- [ ] `docs/features/run.md`, `groups.md` and `status.md` match, and the README where it speaks of
      these.
- [ ] Items 1 to 3 have tests that fail on the commit before the change.

## Notes

- `docs/research/2026-12-24-use-it-as-an-agent.md`, part 5.
- `src/main.rs` (`Cli::parse` ends the process with 2), `status` and `saved_line` in `src/cmd.rs`.

## Log

- 2026-12-24: filed from the research turn on using qrun as an agent.
