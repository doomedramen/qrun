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
6. With `QRUN_CONFIG` set but empty, the config file is left out without a word, and every group gets
   limit 1.
7. `cancel` on a job that has already ended, but was not collected, prints `cancelled task ID`, exit 0.
   A `wait` after it reports the job's own result, for example `ok (exit 0)`.
8. True, but in no doc: the command line is run by `sh`, so `qrun run -- A=1 CMD` and shell builtins
   work; the job also gets `PUEUE_GROUP` and `PUEUE_WORKER_ID` in its environment; the caller's umask,
   nice value and `ulimit` do not reach it; `wait` answers `task ID is gone` when the saved `.log` was
   deleted and only the `.json` is left. `submit --help` does not explain its options.
9. A job that would have gone on by itself can still be refused. Job A runs
   `qrun run -g b -- echo in & sleep 4`, or its `run` has a 4 s alarm; job B's `run -g a` is refused with
   "neither would end", though A would have ended. qrun cannot see this, and `docs/features/run.md` and
   the decision's Consequences name the background case. But "Nobody is refused by a guess" in
   `docs/decisions/2026-12-24-refuse-the-wait-that-closes-a-circle.md` and "neither would end" in the
   message claim too much, and the time-limit case is in no doc. Soften the message and `run.md`; correct
   the decision by a new record.
10. A cut line can leave the terminal changed (`src/tail.rs`, `Display for Line`).
    a. A cut line also loses a reset. After a short line opens red,
       `perl -e 'print "\e[31mred starts\n", "z" x 600, "\e[0m\nplain\n"; exit 3'` prints `ESC[31m` and
       never `ESC[0m`, so at a terminal later lines and the result line stay red.
       `docs/features/run.md` ("it cannot change how the lines after it look") and the decision
       overlook this. Fix: end the output with a reset if a printed line had a code, or keep the
       resets of a cut line.
    b. Only `ESC` codes are removed, so U+009B (one-character CSI) and `\x0e` (shift out) in a cut
       line still reach the terminal. Rare, and no text is lost.
11. The line that refuses a job's own group is wrong in two cases (`refusal` in `src/holders.rs`).
    a. For `wait` it says "run this command without qrun". There is no such way to wait: in a queued
       script, `id=$(qrun submit -- X); qrun wait $id` is refused, X stays queued and runs later, and an
       agent that follows the advice for X runs it twice.
    b. Job A submits X in another group and waits for nobody; X calls `run` in A's group. "Would wait for
       itself" is not true: A would have ended. The refusal itself is as `docs/features/run.md` says.
12. A job that the wrapper refuses because it cannot be recorded never runs, yet shows as `failed (exit 125)`,
    with the reason only in its output (documented in `docs/features/log.md`). `not started` would fit better.
13. A command can be too long for qrun and not for the system, because the shell gets all of it, quoted, as one
    string. The job is then `not started`, "Argument list too long", but only when its turn comes. On macOS that takes
    1 MB; on Linux, by the manual, 128 KiB, which a few thousand file names reach (not run there). No doc says so.
    ([Finding](../../docs/research/2026-12-24-what-names-the-queue.md), part 2.)
14. Two wordings. Point 3 of `docs/decisions/2026-12-24-limit-on-the-whole-report.md` still gives the header with
    `full log PATH` and does not point to `2026-12-24-details-of-the-notes.md`, which replaced it. And
    `docs/features/run.md` says that a job cancelled before it ran "has no result", but qrun saves a `cancelled`
    result for it: "never ran" would be exact.
15. On Linux, after a job that emptied its own log (`> /dev/stderr`), `run` prints about 500 raw NUL bytes to the
    agent (496 of the 755 bytes of the report) and never says that output was lost. Cut runs of NUL bytes and say
    it in one line. The record `docs/decisions/2026-12-24-a-job-can-empty-its-own-log-on-linux.md` does not weigh
    that append mode would avoid the NUL bytes, too.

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
- [ ] The message of the refused wait and `docs/features/run.md` no longer claim that neither job would
      end, `run.md` names the job left in the background and the `run` with a time limit, and a new
      decision record corrects "Nobody is refused by a guess" in
      `docs/decisions/2026-12-24-refuse-the-wait-that-closes-a-circle.md`. A test checks the message.
- [ ] After a cut line, a colour or other setting that the output opened does not stay on for later lines or
      the result line, U+009B and `\x0e` in a cut line do not reach the terminal, `docs/features/run.md`
      and `docs/decisions/2026-12-24-how-a-cut-line-looks.md` match (a changed decision by a new
      record), and a test checks it.
- [ ] A refused `wait` says something that can be done, and that the task is still queued if it is. The line
      claims "would wait for itself" only where that is so. `docs/features/run.md`, `submit-wait.md` and the
      README match, and a test checks both lines.
- [ ] A job that the wrapper refuses because it cannot be recorded is reported as `not started`, not as
      `failed (exit 125)`, `docs/features/log.md` matches, and a test checks it.
- [ ] `docs/features/run.md` says how long a command can be on macOS and on Linux, the latter tried there, and
      what happens beyond that.
- [ ] Point 3 of the decision on the limit points to the decision that replaced it, and `docs/features/run.md` says "never ran" where it said "has no result".
- [ ] On Linux, `run` prints no run of NUL bytes from a log that a job emptied, and says in one line that output was
      lost; `docs/features/run.md` says so, and a test checks it. The record
      `docs/decisions/2026-12-24-a-job-can-empty-its-own-log-on-linux.md` says whether the job's log is opened in
      append mode, which would avoid the NUL bytes too, and why.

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
