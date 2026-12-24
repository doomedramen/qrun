---
title: Exit with the job's code when the reader of the output goes away
status: done
milestone: 2. Hardened
priority: P1
area: cli
created: 2026-12-24
raised-by: agent
owner: loop-implementer
branch: 2026-12-24-closed-pipe-exit-code
rejections: 0
---

## Problem

When whatever reads qrun's output closes it early (`| head`, `| grep -q`), `run` and `wait` panic:
four lines about `stdio.rs` and "Broken pipe" on stderr, and exit 101, also for a job that passed.
`docs/goals.md` lists a wrong exit code under "Must never happen". Steps to see it, in bash:
`set -o pipefail; qrun run --tail 20000 -- seq 20000 | head -1; echo $?`.
`log --print | head -1` prints `qrun: cannot print the log: Broken pipe (os error 32)` and exits 125.

## Acceptance criteria

The behaviour is decided: `docs/architecture.md`, "Exit codes".

- [x] `run` and `wait` whose stdout is closed early print nothing about it and exit with the job's
      code, 0 and non-zero.
- [x] The same when stderr is closed: the note "queued task" ends neither a `run` nor a `submit`. Today
      `submit` then queues the job, prints no id and exits 101 (seen).
- [x] `submit`, `status`, `log` and `log --print` say nothing either when their reader goes away, and
      exit 0.
- [x] Another failure to write (a full disk) is one line on stderr. `run` and `wait` still exit with the
      job's code, the other commands with 125.
- [x] Each behaviour has a test that fails on the commit before the change.

## Notes

- `docs/research/2026-12-24-use-it-as-an-agent.md`, part 3.
- `println!` and `eprintln!` panic when they cannot write. They are used all through `src/cmd.rs`.

## Log

- 2026-12-24: filed from the research turn on using qrun as an agent.
- 2026-12-24: criteria added from the review of `2026-12-24-submit-prints-queued-note`.
- 2026-12-24: plan of milestone 2: the open exit codes decided, two criteria on stderr joined.
- 2026-12-24: done. New `src/out.rs` does every write to stdout and stderr; `cmd.rs` and `main.rs` no
  longer use `println!` or `eprintln!`, and clippy now refuses them in `cmd.rs`. `cancel` behaves like
  `submit`. A `status` table that nobody read does not count as shown. Docs: architecture ("Exit
  codes", the parts), status, README.
  A full disk is stood in for by a file at the size limit of the process (`RLIMIT_FSIZE`), since macOS
  has no `/dev/full`.
  Evidence, all on macOS; Linux was not tried:
  - Before the change, with only the tests added:
    `scripts/q run -g heavy -- cargo test --test integration -- closed that_cannot_be_written`:
    the 5 new tests failed, each with exit 101 where another code was expected.
  - After it, `scripts/q run -g heavy -- cargo test`: exit 0, 88 integration tests and 6 of `tests/q.rs`
    passed.
  - `cargo build`, `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check`: exit 0.
  - By hand in bash with `pipefail` and a `QRUN_HOME` of its own: `run --tail 20000 -- seq 20000 | head -1`
    exits 0, the same with `exit 7` in the job exits 7, `wait` on it 7, `log --print | head -1` 0; no
    message about the pipe in any.
- 2026-12-24: rebased onto `main` with `2026-12-24-job-that-calls-qrun-hangs` in it (conflict in
  `src/cmd.rs`: both changes kept). Build and lint again exit 0; `scripts/q run -g heavy -- cargo test`:
  exit 0, 93 integration tests and 6 of `tests/q.rs` passed.
- 2026-12-24: closed by the merger. Output that cannot be written no longer panics: `run` and `wait` exit
  with the job's code. Review verdict: approve, no follow-ups. After rebasing onto `main`: `cargo build`,
  `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check`, `cargo run -- status` exit 0;
  `scripts/q run -g heavy -- cargo test` exit 0 (93 integration tests and 6 of `tests/q.rs` passed).
