---
title: Say only what is true when run refuses, and print no more than the job wrote
status: in-progress
milestone: 2. Hardened
priority: P2
area: cli
created: 2026-12-24
raised-by: agent
owner: loop-implementer
branch: 2026-12-24-what-run-refuses-and-prints
rejections: 0
blocked-by: 2026-12-24-small-cli-faults.md, 2026-12-24-unreadable-queue-file.md
---

## Problem

Faults in the lines with which qrun refuses a command, and in how it prints a job's output. Each is small. They
come from `2026-12-24-small-cli-faults.md` and keep their numbers from there.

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
15. On Linux, after a job that emptied its own log (`> /dev/stderr`), `run` prints about 500 raw NUL bytes to the
    agent (496 of the 755 bytes of the report) and never says that output was lost. Cut runs of NUL bytes and say
    it in one line. The record `docs/decisions/2026-12-24-a-job-can-empty-its-own-log-on-linux.md` does not weigh
    that append mode would avoid the NUL bytes, too.
16. When a daemon has started without a queue file that it could not read, `wait` on a job of the old queue says
    `task N is gone (cancelled or already removed?)`, exit 125, and nothing of the queue that was lost.

17. `docs/decisions/2026-12-24-details-of-the-notes.md` (line 25) and the comment at `tests/integration.rs` line 580
    still say that a cancelled job "has no result". qrun saves a `cancelled` result for it: "never ran" is exact.

## Acceptance criteria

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
- [ ] On Linux, `run` prints no run of NUL bytes from a log that a job emptied, and says in one line that output was
      lost; `docs/features/run.md` says so, and a test checks it. The record
      `docs/decisions/2026-12-24-a-job-can-empty-its-own-log-on-linux.md` says whether the job's log is opened in
      append mode, which would avoid the NUL bytes too, and why.
- [ ] `wait` on a job whose queue file could not be read says so, `docs/features/submit-wait.md` matches, and a
      test checks it.
- [ ] The decision record and the comment of item 17 say "never ran".

## Notes

- `src/deadlock.rs` and `src/holders.rs` (refusals), `src/tail.rs` and `src/out.rs` (output), `src/jobs.rs` (the
  wrapper that records a job).
- `docs/research/2026-12-24-jobs-that-call-qrun.md`, parts 2 and 3, for item 11.

## Log

- 2026-12-24 (orchestrator): split from `2026-12-24-small-cli-faults.md`, which had grown to more than one sitting.
- 2026-12-24 (orchestrator): item 16 and its criterion added from the review of `2026-12-24-unreadable-queue-file.md`.
- 2026-12-24: item 17 and its criterion added from the review of `2026-12-24-small-cli-faults`.
