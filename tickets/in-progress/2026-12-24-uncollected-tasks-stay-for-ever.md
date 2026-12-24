---
title: Clean up finished jobs that nobody waited for
status: in-progress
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

- [ ] The output and the environment of a finished job that nobody collected are gone from the daemon at
      the first pruning more than 7 days after it ended (`docs/features/log.md`, "Pruning").
- [ ] Until then `wait ID` and `log ID` give its result as today.
- [ ] A queued or running job is never touched, however old it is.
- [ ] The README agrees.
- [ ] Each behaviour has a test that fails on the commit before the change.

## Notes

- `docs/research/2026-12-24-docs-against-code.md`, part 2, and edge case 14 of
  `docs/research/2026-12-24-spec-research.md`.
- Removing a task needs the lock file, as collecting does. A test can give a task an old end in
  `state.json` while no daemon runs.
- `prune_logs` in `src/cmd.rs` runs each time a task is collected.

## Log

- 2026-12-24: filed from the research turn on docs against code.
- 2026-12-24: plan of milestone 2: the time decided.
