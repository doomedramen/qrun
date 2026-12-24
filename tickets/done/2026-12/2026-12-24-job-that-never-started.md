---
title: Do not report a job that never started as a job that failed with exit 1
status: done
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

- [x] `-C` with a file, or with a directory that cannot be entered: one line that starts with
      `qrun: bad directory`, exit 125, and nothing is queued.
- [x] When a job cannot be started once its turn has come, `run` and `wait` print one line with the reason
      and the result line with `not started (exit 125)`, and exit 125 (`docs/features/run.md`, "Errors").
- [x] A later `wait` gives the same answer from the saved result.
- [x] `docs/features/log.md` lists every result word and what it means, and `run.md` links to it.
- [x] Each behaviour has a test that fails on the commit before the change.
- [x] A job starts also when the caller's `PATH` holds no `sh`: `PATH=/nonexistent qrun run -- /bin/echo hi`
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
- 2026-12-24 (implementer): done.
  - `-C` is looked up with a `.` after it, which works only for a directory that may be entered.
  - `Outcome::Other` is now `NotStarted`, with the reason, and `Lost` (pueue's `Errored`). The reason is saved
    as `reason` in the `.json`; there is no log. What the plan had left open, and the exit code of `error`
    (125, was 1), is in `docs/decisions/2026-12-24-report-of-a-job-that-never-started.md`.
  - Jobs are started with `/bin/sh`, in both places. In a job `$0` is now `/bin/sh`, was `sh`.
  - The three new tests in `tests/integration.rs` failed with the old `src/`:
    `scripts/q run -g heavy -- cargo test --test integration -- a_bad_directory a_job_that_never a_job_starts_when`,
    0 passed, 3 failed (exit 101; codes 1 instead of 125, 0 instead of 125 and 1 instead of 0). The second one
    stopped there at `log`, before it came to `run` and `wait`; the research note shows those with exit 1.
  - With the change, on macOS: `scripts/q run -g heavy -- cargo test`: 59 unit, 119 integration and 4 `scripts/q`
    tests passed, exit 0. `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check`: clean.
    `cargo run -- status` with a private `QRUN_HOME`: `qrun: queue empty`, exit 0. Not run on Linux.
  - By hand, the commands of this ticket: `bad directory .../f: Not a directory (os error 20)`, exit 125;
    `task 1 cannot start in .../d: No such file or directory` and `task 1 not started (exit 125)` from `run` and
    from a later `wait`; `hi`, exit 0, with `PATH=/nonexistent`.
- 2026-12-24: review: approve. Merged by the merger; after the rebase onto `main`, `cargo build`,
  `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check`, `cargo run -- status` and
  `scripts/q run -g heavy -- cargo test` (119 and 4 passed): all exit 0. One follow-up, added to
  `2026-12-24-small-cli-faults.md`.
