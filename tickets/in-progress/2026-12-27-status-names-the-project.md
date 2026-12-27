---
title: Show in `status` which project a job belongs to
status: in-progress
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

- [ ] The table of `status` and `status --watch` shows the project of each job, also when the job runs in a subfolder or in a linked worktree, wherever that
      lies. All worktrees of one repository have the same name.
- [ ] The name is that of the folder of the repository itself (the main checkout), not of the remote: it is always there and is what the person calls it on their disk.
      A bare repository with worktrees, and a submodule, get a sensible name; the log says which.
- [ ] Outside a repository, or when the directory is gone or cannot be read, the directory is shown as today and nothing fails.
- [ ] The directory still tells two worktrees of one project apart.
- [ ] The table still fits 80 columns for ordinary names, with a useful part of the command. What gives way, and in which order, is decided and written down.
- [ ] No `git` is started. `status --watch`, which looks every second, does not read the same files again and again, and a directory that hangs
      (a network drive) does not hold up `status`.
- [ ] The mark `(nobody waits)`, "A repeated check" and `--json` stay as they are. Whether `--json` gets the name too is decided and noted.
- [ ] `docs/features/status.md` describes it with a named test for each statement.

## Notes

- `docs/decisions/2026-12-27-the-mark-of-a-job-that-was-left.md` and `src/fmt.rs` have the widths of today.
- In a linked worktree `.git` is a file with `gitdir: PATH`, and `commondir` in that folder leads to the repository.
- `2026-12-27-status-prints-codes-of-a-command-raw.md` changes the same table: a name can hold control characters too.

## Log

- 2026-12-27 (orchestrator): filed at the human's request.
- 2026-12-27: review: reject. Two worktrees of one project whose folders have the same name look alike (criterion 4). Back to a fresh implementer, with two small points: a `modules` folder in the path of a `.git` file, and a dead drive behind a `.git` file in `docs/architecture.md`.
