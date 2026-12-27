---
title: Let `status` tell whose a job is, and that its wait was stopped
status: done
milestone: 3. Released
priority: P2
area: cli
created: 2026-12-26
raised-by: human
owner: loop-implementer
branch: 2026-12-26-status-tells-whose-job-was-left
rejections: 0
blocked-by: 2026-12-26-stopped-wait-says-the-job-goes-on.md
---

## Problem

Somebody who has just stopped an agent, or a person who looks at a full queue, wants to know which job was left and whose it is.
`status` answers neither. It cuts a long directory at its end, so that the same command from two worktrees gives two lines that differ
in the id only. And a job whose `run` or `wait` was stopped looks like any other. The human chose on 2026-12-26 to change both
(`docs/decisions/2026-12-26-answers-to-the-review-pack-of-milestone-2.md`).

## Acceptance criteria

- [x] A directory that is too long for its column loses its start, not its end, and the cut is visible.
- [x] A queued or running job is marked in the table if somebody waited for it with `run` or `wait`, each such wait was stopped
      (also by KILL), and nobody waits now.
- [x] No mark for a job that was only submitted, for one that somebody still waits for, or for one that qrun cannot tell about, such as
      a job of an older qrun.
- [x] A new `wait` takes the mark away.
- [x] The mark is no change for "A repeated check": a repeated `status` still gets the "do not poll" line.
- [x] What qrun writes down for this is gone when the job is collected or pruned, and refuses nobody: the check for jobs that
      wait for each other works as before.
- [x] The README's block for agents does not get longer by this, and does not tell agents to look.
- [x] `docs/features/status.md` (the table, and whether `--json` has the mark) and `docs/architecture.md` (the files) describe it, with
      a named test for each statement. The word for the mark is recorded in `docs/decisions/`.

## Notes

- `docs/research/2026-12-25-a-job-nobody-waits-for.md`, "Option 3 in detail": the files in `waits/`, written today only for waits
  inside a job, could tell the cases apart. Today whoever finds one without a lock deletes it.
- `docs/research/2026-12-26-a-day-with-only-the-readme.md`, part 6: the two worktrees.
- It waits for `2026-12-26-stopped-wait-says-the-job-goes-on.md` because both change how `run` and `wait` wait and end.
- `2026-12-26-status-watch-for-people.md` draws the same table.

## Log

- 2026-12-26: filed from the human's yes to the ideas in the review pack of milestone 2.
- 2026-12-27, implementer: done on the branch.
  - **What.** New `src/waited.rs`: each new task gets a file `waited/ID` before the daemon has it, and each `run` and `wait` holds a shared
    `fcntl` lock on it. A file with text and without a lock is a job whose waits were all stopped; `status` and `--watch` put
    `(nobody waits)` before its command. `waits/` and `src/deadlock.rs` are unchanged. `fmt::cell_end` cuts a directory at its start, by
    columns (`unicode-width`, which pueue already brings along).
  - **Decisions by me**, in `docs/decisions/2026-12-27-the-mark-of-a-job-that-was-left.md`: the words, not in `--json`, no mark where qrun is not
    sure. Known limit, documented: a wait of an older qrun for a job that this version has queued is not seen.
  - **Mac.** `cargo clippy --all-targets -- -D warnings`: no issues. `cargo fmt --check`: clean. `scripts/q run -g heavy -- gtimeout 600 cargo test
    --offline`: exit 0, integration 257 passed, 0 failed (task 939, 1m27s).
  - **Linux** (OrbStack, Ubuntu): `cargo clippy --all-targets -- -D warnings` clean; `timeout 600 cargo test` through the queue: exit 0,
    integration 259 passed, 0 failed (task 941, 1m18s), with `a_wait_in_another_pid_namespace_is_seen`; `unshare` works there. Its folder is removed.
  - After both suites only a comment in `src/waited.rs` and this log changed; build, clippy and fmt were run again.
  - **By hand** in a `QRUN_HOME` of its own, with the installed older qrun beside this one: the older one leaves `waited/` alone, its own job gets no
    mark also after a `wait` of this version was killed, and what it leaves behind by a `cancel` is gone after the next collected job. A `wait`
    under `sandbox-exec` that may not write to the daemon's directory took the mark away, and KILL brought it back. The trial daemon is stopped and removed.
  - Criteria and tests: 1 `a_directory_loses_its_start_and_fills_its_columns`, `the_table_has_a_line_for_each_task_and_the_json_all_of_it`; 2 to 4
    `a_job_is_marked_once_each_wait_for_it_was_stopped`, `a_job_of_which_nothing_is_known_gets_no_mark`; 5
    `the_mark_is_no_change_for_a_repeated_status`; 6 `what_is_known_about_waits_goes_with_the_task`, and the tests of jobs that wait for each
    other as they were; 7 `src/instructions.md` and the block in the README are unchanged; 8 the docs, checked by `tests/docs.rs`.
- 2026-12-27, implementer: three changes of wording from the review, in `status.md`, the decision record (points 3 and "Why" 1) and `architecture.md`;
  no code. `scripts/q run -g heavy -- gtimeout 280 cargo test --offline --test docs`: exit 0.
- 2026-12-27, merger: merged. `status` marks a job that was left with `(nobody waits)` and cuts a long directory at its start. Review:
  approved, and the changes it asked for were made. After the rebase on f561b02: `cargo build`, `cargo clippy --all-targets -- -D warnings`,
  `cargo fmt --check`, `cargo test --no-run`: exit 0. Mac: `scripts/q run -g heavy -- gtimeout 600 cargo test`: exit 0, integration 257
  passed (task 959). Linux (OrbStack): clippy clean, `timeout 600 cargo test` through the queue: exit 0, integration 259 passed (task 960).
