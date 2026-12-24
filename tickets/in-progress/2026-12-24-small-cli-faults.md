---
title: Fix small faults an agent meets on the command line
status: in-progress
milestone: 2. Hardened
priority: P2
area: cli
created: 2026-12-24
raised-by: agent
owner: loop-implementer
branch: 2026-12-24-small-cli-faults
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
6. With `QRUN_CONFIG` set but empty, the config file is left out without a word, and every group gets
   limit 1.
7. `cancel` on a job that has already ended, but was not collected, prints `cancelled task ID`, exit 0.
   A `wait` after it reports the job's own result, for example `ok (exit 0)`.
8. True, but in no doc: the command line is run by `sh`, so `qrun run -- A=1 CMD` and shell builtins
   work; the job also gets `PUEUE_GROUP` and `PUEUE_WORKER_ID` in its environment; the caller's umask,
   nice value and `ulimit` do not reach it; `wait` answers `task ID is gone` when the saved `.log` was
   deleted and only the `.json` is left. `submit --help` does not explain its options.
13. A command can be too long for qrun and not for the system, because the shell gets all of it, quoted, as one
    string. The job is then `not started`, "Argument list too long", but only when its turn comes. On macOS that takes
    1 MB; on Linux, by the manual, 128 KiB, which a few thousand file names reach (not run there). No doc says so.
    ([Finding](../../docs/research/2026-12-24-what-names-the-queue.md), part 2.)
14. Two wordings. Point 3 of `docs/decisions/2026-12-24-limit-on-the-whole-report.md` still gives the header with
    `full log PATH` and does not point to `2026-12-24-details-of-the-notes.md`, which replaced it. And
    `docs/features/run.md` says that a job cancelled before it ran "has no result", but qrun saves a `cancelled`
    result for it: "never ran" would be exact.

Items 9 to 12 and 15 are now in `2026-12-24-what-run-refuses-and-prints.md`. The numbers stay as they were.

## Acceptance criteria

- [ ] A usage error exits 125. `--help` and `--version` still exit 0.
- [ ] An empty `QRUN_GROUP` counts as not set. `-g ''` is an error of one line, exit 125.
- [ ] The `status` table has one line for each task, each newline of a command shown as a space, as
      in the "saved result" line. `--json` is unchanged.
- [ ] `docs/features/run.md` says how exact `ran` is, and what `killed (exit 137)` can mean.
- [ ] `docs/features/run.md`, `groups.md` and `status.md` match, and the README where it speaks of
      these.
- [ ] An empty `QRUN_CONFIG` counts as not set.
- [ ] `cancel` on a job that ended by itself prints what `docs/features/cancel.md` ("Behaviour") says,
      exit 0.
- [ ] The facts in item 8 are in `docs/features/run.md` and `log.md`, and `submit --help` explains its
      options as `run --help` does.
- [ ] Items 1 to 3, 6 and 7 have tests that fail on the commit before the change.
- [ ] `docs/architecture.md` ("Task identity") names the one way in which two tasks can still share an id: `pueue restart` on a finished job that nobody collected copies its label. No code is needed.
- [ ] `docs/decisions/2026-12-24-ids-of-tasks-qrun-did-not-queue.md` says that the third task added with a `pueue` client is `1000000002`. That holds only if qrun has queued nothing there, because pueue counts all tasks.
- [ ] `docs/features/run.md` says how long a command can be on macOS and on Linux, the latter tried there, and
      what happens beyond that.
- [ ] Point 3 of the decision on the limit points to the decision that replaced it, and `docs/features/run.md` says "never ran" where it said "has no result".

## Notes

- `docs/research/2026-12-24-use-it-as-an-agent.md`, part 5, and for items 6 to 8
  `docs/research/2026-12-24-docs-against-code.md`, part 3.
- `src/main.rs` (`Cli::parse` ends the process with 2), `status` and `saved_line` in `src/cmd.rs`.

## Log

- 2026-12-24: filed from the research turn on using qrun as an agent.
- 2026-12-24: items 6 to 8 and their criteria added by the research turn on docs against code.
- 2026-12-24: criteria added from the review of `2026-12-24-submit-prints-queued-note`.
- 2026-12-24: plan of milestone 2: the answer of `cancel` decided.
- 2026-12-24: item 9 and its criterion added from the review of `2026-12-24-two-jobs-wait-for-each-other`.
- 2026-12-24: item 10 and its criterion added from the review of `2026-12-24-cut-line-hides-its-end`.
- 2026-12-24: item 11 and its criterion added by the research turn on jobs that call qrun (`docs/research/2026-12-24-jobs-that-call-qrun.md`, parts 2 and 3).
- 2026-12-24: item 12 and its criterion added from the review of `2026-12-24-job-that-never-started`.
- 2026-12-24: item 13 and its criterion added by the research turn on job queues (`docs/research/2026-12-24-what-names-the-queue.md`, part 2).
- 2026-12-24: item 14 and its criterion added from the review of `2026-12-24-notes-of-run-and-submit`.
- 2026-12-24: item 15 and its criterion added from the review of `2026-12-24-linux-dev-stderr-empties-log`.
- 2026-12-24 (orchestrator): split, because it had grown to more than one sitting. Items 9 to 12 and 15 and their
  criteria went to `2026-12-24-what-run-refuses-and-prints.md`.
