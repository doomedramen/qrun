---
title: Do not report a job that never started as a job that failed with exit 1
status: in-progress
milestone: 2. Hardened
priority: P2
area: cli
created: 2026-12-24
raised-by: agent
owner: loop-implementer
branch: 2026-12-24-job-that-never-started
rejections: 0
---

## Problem

`docs/features/run.md` ("Errors") says that a bad directory is one line, exit 125. That holds
only for a directory that does not exist when the job is queued. In these cases pueue cannot
start the job, and `run` and `wait` print pueue's text as if it were the job's output, then
`task N error (exit 1)`, and exit with 1:

- `-C` names a file, or a directory the user may not enter:
  `echo > f; qrun run -C f -- true`.
- the directory is deleted while the job is queued, as happens with a git worktree:
  `mkdir d; qrun submit -- sleep 2; (sleep 1; rmdir d) & qrun run -C d -- true`.

An agent takes exit 1 for a failed test. The README says "The exit code is the job's own", and no
doc mentions the word `error`.

## Acceptance criteria

- [ ] `-C` with a file, or with a directory that cannot be entered: one line that starts with
      `qrun: bad directory`, exit 125, and nothing is queued.
- [ ] When a job cannot be started once its turn has come, `run` and `wait` print one line with the reason
      and the result line with `not started (exit 125)`, and exit 125 (`docs/features/run.md`, "Errors").
- [ ] A later `wait` gives the same answer from the saved result.
- [ ] `docs/features/log.md` lists every result word and what it means, and `run.md` links to it.
- [ ] Each behaviour has a test that fails on the commit before the change.
- [ ] A job starts also when the caller's `PATH` holds no `sh`: `PATH=/nonexistent qrun run -- /bin/echo hi`
      prints `hi`, exit 0. Today it is `error (exit 1)`. The job still gets the caller's `PATH`.

## Notes

- `docs/research/2026-12-24-docs-against-code.md`, part 1.
- `queue` in `src/cmd.rs` checks the directory with `canonicalize` only. `Outcome::Other` in
  `src/pueue.rs` stands for pueue's `FailedToSpawn`, `Errored` and `DependencyFailed`.
- For the `PATH`: `docs/research/2026-12-24-pueue-boundary.md`, part 3. `shell_command` in `src/jobs.rs`
  names `sh` twice without a path.

## Log

- 2026-12-24: filed from the research turn on docs against code.
- 2026-12-24: plan of milestone 2: word and exit code decided.
- 2026-12-24: criterion on `PATH` added by the research turn on the pueue boundary.
