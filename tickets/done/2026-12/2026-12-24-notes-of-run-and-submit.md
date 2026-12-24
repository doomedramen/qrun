---
title: Tell an agent what is ahead, what it attached to and what it has not read
status: done
milestone: 2. Hardened
priority: P2
area: cli
created: 2026-12-24
raised-by: human
owner: loop-implementer
branch: 2026-12-24-notes-of-run-and-submit
rejections: 0
blocked-by: 2026-12-24-long-lines-unbounded-output.md
---

## Problem

The human chose four changes to the short lines that `run`, `submit` and `wait` print
(`docs/decisions/2026-12-24-review-pack-recommendations.md`, 2, 4, 5 and 6). Today:

- An agent that fixes its code and repeats the command attaches to the job that already runs, and takes
  the result from before the fix for the new one.
- When a harness kills `run` and the job ends after that, nobody reads the result, and the same command
  runs the whole job again without a word.
- The note at queueing does not say how long the queue is, so an agent cannot choose between `run` and
  `submit`, or between waiting and coming back.
- When output is cut, the path of the log is printed twice, in the header and in the result line.

## Acceptance criteria

The behaviour is decided; the wording is in `docs/features/run.md`.

- [x] The "queued" note says `, N ahead`, and says nothing about it when the job starts at once
      ("Behaviour", item 3). Shown with a limit of 1 and with a limit of 2.
- [x] The "attached" note has its two forms, for a job that has started and for one that has not
      ("Dedupe").
- [x] The line about a result that nobody has read is printed by `run` and `submit` when that section says
      so, and in none of the cases it excludes ("A result nobody has read"). `qrun wait ID` with the id it
      names prints that result.
- [x] `submit` still prints only the id on stdout, after its notes.
- [x] The header no longer names the log, neither when lines are left out nor when long lines are cut
      ("Output"). The result line does, as before.
- [x] The README matches: the behaviour notes, the example of the output, and the block for agents, which says
      in a few words what `N ahead` and `does not see later changes` mean for the agent.
- [x] Each of the four has a test that fails on the commit before the change.

## Notes

- `docs/decisions/2026-12-24-details-of-the-notes.md` (2 to 5) has the details and why.
- `queue`, `note_queued` and `report` in `src/cmd.rs`. `queue` already has all tasks of the daemon, finished
  ones included, and holds the lock.
- It waits for `2026-12-24-long-lines-unbounded-output.md`, which rewrites the header. That ticket still
  puts the path into the header; this one takes it out.
- "Under Gemini CLI" in the same doc is milestone 3, not part of this. It uses "ahead" too.

## Log

- 2026-12-24: filed from the human's answers to the review pack of milestone 1.
- 2026-12-24 (implementer): built. The notes are in `note` and `unread` in `src/cmd.rs` (they replace
  `note_queued`), the count in `Snapshot::ahead` in `src/pueue.rs`, the header in `src/tail.rs`.
  What is ahead is counted in the daemon's answer from after the job was queued.
  One gap, decided and added to `docs/features/run.md` and to the decision on these notes, point 4: a newer job
  that was cancelled before it ran does not hide an unread result, because it has none.
- Evidence: `scripts/q run -g heavy -- cargo test`: exit 0, 124 integration tests and all unit tests pass.
  `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check` and `cargo build`: clean.
  With `src/` from the commit before and the new `tests/integration.rs`, these fail:
  ahead: `the_queued_note_says_how_many_are_ahead` (limits 1 and 2);
  attached: `the_attached_note_says_whether_the_job_has_started`, `submit_then_wait_and_dedupe`;
  unread: `a_result_that_nobody_has_read_is_named` (through `submit` and `run`, the cases left out, and `wait`
  with the id that is named); header: `a_long_line_is_cut_and_the_log_keeps_it`,
  `a_report_has_at_most_25000_characters_by_default`. The id alone on stdout is checked by `submit_then_wait_and_dedupe`.
- 2026-12-24 (merger): closed. `run`, `submit` and `wait` say what is ahead, what a job was attached to and
  which result nobody has read; the header no longer names the log. Review: approve. On the rebased branch,
  `cargo build`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check`, `cargo run -- status` and
  `scripts/q run -g heavy -- cargo test` (124 integration and 4 `q` tests among them) exit 0.
