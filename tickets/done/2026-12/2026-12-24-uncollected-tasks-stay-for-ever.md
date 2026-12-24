---
title: Clean up finished jobs that nobody waited for
status: done
milestone: 2. Hardened
priority: P2
area: logs
created: 2026-12-24
raised-by: agent
owner: loop-implementer
branch: 2026-12-24-uncollected-tasks-stay-for-ever
rejections: 0
---

## Problem

A task leaves the daemon only when a `run`, `wait` or `cancel` collects it. After a `submit` that
nobody waits for, or a `run` that a harness killed, the finished task stays in the daemon for
ever: its output in `daemon/task_logs/`, and its whole environment in `state.json`, which is also
part of every answer to `status`. `status` does not show it, and the pruning after 7 days covers
only saved logs. The README says that logs "are pruned after 7 days", and no doc says that this
leaves out uncollected jobs. Steps to see it: `qrun submit -- seq 100000`, let it end, set the date
of `$QRUN_HOME/daemon/task_logs/*` back three weeks, `qrun run -- true`: the file is still there.

## Acceptance criteria

- [x] The output and the environment of a finished job that nobody collected are gone from the daemon at
      the first pruning more than 7 days after it ended (`docs/features/log.md`, "Pruning").
- [x] Until then `wait ID` and `log ID` give its result as today.
- [x] A queued or running job is never touched, however old it is.
- [x] The README agrees.
- [x] Each behaviour has a test that fails on the commit before the change.

## Notes

- `docs/research/2026-12-24-docs-against-code.md`, part 2, and edge case 14 of
  `docs/research/2026-12-24-spec-research.md`.
- Removing a task needs the lock file, as collecting does. A test can give a task an old end in
  `state.json` while no daemon runs.
- `prune_logs` in `src/cmd.rs` runs each time a task is collected.

## Log

- 2026-12-24: filed from the research turn on docs against code.
- 2026-12-24: plan of milestone 2: the time decided.
- 2026-12-24, implementer: `finalize` in `src/cmd.rs` now also calls `prune_tasks`: under the lock that
  collecting holds, it asks the daemon for its tasks and removes, in one request, every finished one
  that ended more than 7 days ago. It runs after the caller's own result is saved, and a failure is
  left for the next pruning. README, `log.md` ("Works when") and `architecture.md` agree.
  - `scripts/q run -g heavy -- cargo test`: exit 0; 45 unit tests, 95 integration
    tests and 6 of `scripts/q` passed. `cargo build`, `cargo clippy --all-targets -- -D warnings` and
    `cargo fmt --check`: exit 0.
  - Criteria 1 and 2: `a_finished_task_that_nobody_collected_is_removed_after_a_week` (output file,
    environment and task gone; one hour younger: `log` and `wait` answer as before; an old one that
    is waited for before any pruning still gives its result). Criterion 3:
    `pruning_leaves_queued_and_running_tasks_alone_however_old`, and the unit test
    `only_a_task_that_ended_more_than_a_week_ago_is_old`.
  - On the `src/` of `main` both integration tests fail (`cargo test --test integration`, exit 101):
    the old task is still `Done` in the daemon. What they say about younger, queued and running tasks
    was true before too; it is checked there after a pruning, which the old code does not do. The unit
    test is of a new function, so it has no "before".
  - Both integration tests 10 times in a row: exit 0.
  - Known limit: a `run` or `wait` that is itself stopped (Ctrl-Z, or a sleeping machine) from before
    the job's end until more than 7 days after it can find the result pruned by another command. It
    then says `task ID is gone`, exit 125. The docs promise the result for 7 days, so this is left.
- 2026-12-24: closed by the merger. Finished tasks that nobody collected are removed from the daemon after
  7 days. Review verdict: approve, no follow-ups. After rebasing onto `main`: `cargo build`,
  `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check`, `cargo run -- status` exit 0;
  `scripts/q run -g heavy -- cargo test` exit 0 (95 integration tests and 6 of `tests/q.rs` passed).
