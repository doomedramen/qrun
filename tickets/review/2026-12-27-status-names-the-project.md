---
title: Show in `status` which project a job belongs to
status: review
milestone: 3. Released
priority: P2
area: cli
created: 2026-12-27
raised-by: human
owner: loop-implementer
branch: 2026-12-27-status-names-the-project
rejections: 1
---

## Problem

The human asked on 2026-12-27 to see the name of the repository in the list of tasks, if there is one: "from this i could not tell which
projects have queued items". They looked at `qrun status --watch`:

```
  ID GROUP    STATE     WAITED     RAN DIR                          COMMAND
 982 heavy    running      51s     25s …-looks-like-an-unknown-user gtimeout 600 cargo test
```

Since `2026-12-26-status-tells-whose-job-was-left.md` a long directory loses its start. That tells two worktrees of one project apart, but the name of the
project stands at the start and is gone. One queue serves all projects of the machine, so a person needs both.

## Acceptance criteria

- [x] The table of `status` and `status --watch` shows the project of each job, also when the job runs in a subfolder or in a linked worktree, wherever that
      lies. All worktrees of one repository have the same name.
- [x] The name is that of the folder of the repository itself (the main checkout), not of the remote: it is always there and is what the person calls it on their disk.
      A bare repository with worktrees, and a submodule, get a sensible name; the log says which.
- [x] Outside a repository, or when the directory is gone or cannot be read, the directory is shown as today and nothing fails.
- [x] The directory still tells two worktrees of one project apart.
- [x] The table still fits 80 columns for ordinary names, with a useful part of the command. What gives way, and in which order, is decided and written down.
- [x] No `git` is started. `status --watch`, which looks every second, does not read the same files again and again, and a directory that hangs
      (a network drive) does not hold up `status`.
- [x] The mark `(nobody waits)`, "A repeated check" and `--json` stay as they are. Whether `--json` gets the name too is decided and noted.
- [x] `docs/features/status.md` describes it with a named test for each statement.

## Notes

- `docs/decisions/2026-12-27-the-mark-of-a-job-that-was-left.md` and `src/fmt.rs` have the widths of today.
- In a linked worktree `.git` is a file with `gitdir: PATH`, and `commondir` in that folder leads to the repository.
- `2026-12-27-status-prints-codes-of-a-command-raw.md` changes the same table: a name can hold control characters too.

## Log

- 2026-12-27 (orchestrator): filed at the human's request.
- 2026-12-27 (implementer): done. `src/project.rs` finds the project when `run` or `submit` queues the job and notes it in `projects/ID` in the daemon's
  folder; `status` reads only that. New column `PROJECT`; `DIR` is the place in the project. Decision:
  `docs/decisions/2026-12-27-how-status-names-the-project.md` (names, what gives way, `--json` without the name).
  - Looks at the directory: `status` made none before and makes none now, so a dead network drive cannot hold it up. `run` and `submit` looked at
    it already (`canonicalize`); the new look for `.git` is beside that, before the lock of qrun.
  - Names: a bare repository `store.git` is `store`, one in `hidden/.bare` is `hidden`; a submodule belongs to the project around it (`super`, `./lib`),
    because in two worktrees of that project it would otherwise look the same; a worktree of a submodule has the name of the submodule.
  - Not covered, and in the decision: two different repositories in folders of the same name look the same in the table.
  - Tried by hand with 18 jobs in repositories of all these shapes, with a daemon of its own, in 80 and 150 columns.
  - Evidence, each through `scripts/q run -g heavy --`: `gtimeout 600 cargo test --no-fail-fast` on macOS, exit 0 (task 1007, integration
    263 passed); `timeout 600 cargo test --no-fail-fast` on Linux, exit 0 (task 1008, integration 265 passed). Outside the queue on both:
    `cargo clippy --all-targets -- -D warnings`, no issue; on macOS `cargo fmt --check`, exit 0. Three earlier runs failed on faults of the new
    tests and docs only: rows counted wrong, a test named beside the wrong file, and a comparison of terminals of different widths.
- 2026-12-27: review: reject. Two worktrees of one project whose folders have the same name look alike (criterion 4). Back to a fresh implementer, with two small points: a `modules` folder in the path of a `.git` file, and a dead drive behind a `.git` file in `docs/architecture.md`.
