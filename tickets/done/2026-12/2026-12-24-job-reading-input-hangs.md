---
title: Give every job an empty input, so that a job that reads it does not hang the queue
status: done
milestone: 2. Hardened
priority: P1
area: daemon
created: 2026-12-24
raised-by: agent
owner: loop-implementer
branch: 2026-12-24-job-reading-input-hangs
rejections: 0
---

## Problem

pueue gives a job a pipe as its input and never closes it. A job that reads its input
waits for ever, and every job behind it in the group waits too. Steps to see it:
`qrun run -- cat < /dev/null` never returns. Nor does `qrun run -- rg -l hello`, because
ripgrep searches its input when it gets no path and the input is a pipe. A program that
asks a question hangs in the same way. No doc says what a job's input is.

## Acceptance criteria

- [x] `qrun run -- cat` ends at once with exit 0 and no output, whatever the input of the
      `run` itself is.
- [x] `qrun run -- rg -l WORD`, or a stand-in that reads its input when that is a pipe,
      ends by itself.
- [x] The command shown by `status` and saved in the result file is the one the user gave,
      dedupe works as before, and a job's exit code is unchanged.
- [x] `README.md` says it as `docs/features/run.md` ("Behaviour") does: a job has an empty input, and
      what is piped into `qrun run` does not reach it.
- [x] Each behaviour has a test that fails on the commit before the change.

## Notes

- `docs/research/2026-12-24-pueue-faults-that-reach-qrun.md`, part 1. It names a fix that
  was tried: `exec </dev/null` in the shell lines that pueue runs before the job. Those lines are now in
  `shell_command` in `src/jobs.rs`, which ends in `exec sh -c "$1"`.
- A daemon that already runs goes on giving jobs a pipe until it is replaced
  (`docs/features/daemon.md`, "After an upgrade").

## Log

- 2026-12-24: filed from the research turn on job queues.
- 2026-12-24: plan of milestone 2: the place of the fix put right: the job's shell lines moved to `src/jobs.rs` since this was filed.
- 2026-12-24: done. `shell_command` in `src/jobs.rs` now ends in `exec sh -c "$1" </dev/null`.
  `README.md` has the line under "Behaviour notes"; `docs/features/run.md` already said it and
  now names the three new tests under "Works when".
  - Without the change to `src/jobs.rs`, `scripts/q run -g heavy -- cargo test --test integration
    a_job_that_reads_its_input`: 0 passed, 3 failed. In two the command still ran after 10 s; in the
    third the job never got past reading its input.
  - With it: `scripts/q run -g heavy -- cargo test` exit 0, integration 83 passed. `cargo build`,
    `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check` pass.
  - By hand, in a `QRUN_HOME` of its own: `qrun run -C DIR -- rg -l hello` printed `a.txt`, exit 0
    (ripgrep now searches the directory); `echo piped | qrun run -C DIR -- cat` printed
    `qrun: no output`, exit 0.
  - Not tested: a `run` whose own input is a terminal. The tests use `/dev/null`, a file with
    text and a pipe that stays open.
- 2026-12-24: closed. Review verdict: approve, no follow-ups. Every job now gets an empty input.
  On the branch rebased onto `main`: `cargo build`, `scripts/q run -g heavy -- cargo test`
  (83 integration and 6 other tests passed, qrun task 58 exit 0),
  `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check` all passed.
