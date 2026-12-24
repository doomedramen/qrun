---
title: Say in the "do not poll" line of status what is in the queue
status: done
milestone: 2. Hardened
priority: P2
area: cli
created: 2026-12-24
raised-by: agent
owner: loop-implementer
branch: 2026-12-24-first-status-shows-no-queue
rejections: 0
---

## Problem

`status` answers with the one "no change, do not poll" line when nothing has changed since the last
call by any caller. On a machine shared by several agents, the last caller is often another agent. So
an agent that calls `status` for the first time can be told not to poll, and does not learn whether
anything is queued or running. Seen on `main` at `1abbd35`: agent A got the table; agent B, one second
later and for the first time, got only
`qrun: no change since 1.0s ago; do not poll, a wait returns when its task is done`.

"By any caller" is part of a decision you made
(`docs/decisions/2026-12-24-status-repeat-check.md`), so an agent does not change it.

## Question

Should the one line also say what is in the queue?

1. **Add the counts to the line** (recommended):
   `qrun: 1 running, 2 queued, no change since 20s ago; do not poll, a wait returns when its task is done`.
   Still one line, still by any caller, and a newcomer learns how busy the queue is.
2. Name the way out in the line: `... (qrun status --json shows the queue)`. This also shows a polling
   agent how to go on polling.
3. Compare only with calls of the same agent. qrun has no sure way to know who calls, and guessing (for
   example by parent process) can bring the polling back.
4. Leave it as it is.

It would touch `docs/features/status.md`, the README (behaviour notes and the block for agents),
`src/cmd.rs`, its tests, and the decision named above.

## Answer

The human, 2026-12-24, to "the "do not poll" line also shows how busy the queue is" (question 1 of the
review pack of milestone 1, option 1 above): **yes**.

## Acceptance criteria

- [x] The line is as in `docs/features/status.md` ("A repeated check"), counts and empty queue included.
      When it is printed does not change, and neither do the table and `--json`.
- [x] The README shows the new line in the behaviour notes and in the block for agents.
- [x] A test that fails on the commit before the change shows the counts with one job running and others
      queued, and the line for an empty queue. The choice and order of the counts are unit-tested.

## Notes

- `docs/research/2026-12-24-use-it-as-an-agent.md`, part 4.
- `docs/decisions/2026-12-24-review-pack-recommendations.md` (1),
  `docs/decisions/2026-12-24-details-of-the-notes.md` (1).
- `status` in `src/cmd.rs`. What is remembered in `status-last` stays as it is.
- "Under Gemini CLI" in the same doc is milestone 3, not part of this.

## Log

- 2026-12-24: filed from the research turn on using qrun as an agent.
- 2026-12-24: answered by the human; criteria written, back to open.
- 2026-12-24: built. `Shown::counts` in `src/status_last.rs` makes the counts, `status` in `src/cmd.rs`
  puts them in the line; when the line is printed, the table, `--json` and `status-last` are untouched.
  README: behaviour notes and the block for agents. `docs/features/status.md` already had the line.
  - Before the change, with the tests changed first: `scripts/q run -g heavy -- cargo test --test
    integration status_`: 0 passed, 5 failed, each on the old line without counts.
  - After: `scripts/q run -g heavy -- cargo test`: exit 0 (60 unit, 119 and 4 integration tests passed).
    `status_says_no_change_until_a_task_changes` checks `1 running, 2 queued` and `queue empty`;
    `only_states_that_occur_are_counted_and_running_comes_first` checks the choice and order.
  - `cargo build`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check` and
    `cargo run -- status` (with a `QRUN_HOME` of its own): exit 0.
  - By hand, one job running and two queued, second `status | cat`:
    `qrun: 1 running, 2 queued, no change since 0.0s ago; do not poll, a wait returns when its task is done`;
    after the last job: `qrun: queue empty, no change since 0.0s ago; do not poll, ...`.
  - The tests were run on macOS only; they use nothing that only macOS has.
- 2026-12-24: review: approve. Merged by the merger; after the rebase onto `main`, `cargo build`,
  `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check`, `cargo run -- status` and
  `scripts/q run -g heavy -- cargo test` (120 and 4 passed): all exit 0.
