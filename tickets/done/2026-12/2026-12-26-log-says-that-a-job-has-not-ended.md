---
title: Let `log` say when the job has not ended
status: done
milestone: 3. Released
priority: P2
area: logs
created: 2026-12-26
raised-by: human
owner: loop-implementer
branch: 2026-12-26-log-says-that-a-job-has-not-ended
rejections: 0
---

## Problem

`qrun log ID` of a running job prints the path of a copy that never grows. An agent that looks at the file twice takes the job for
hung. For a queued job `log --print` prints nothing at all. The human chose on 2026-12-26 that `log` says so
(`docs/decisions/2026-12-26-answers-to-the-review-pack-of-milestone-2.md`).

## Acceptance criteria

- [x] For a running job, `log` prints one line on stderr, with and without `--print`:
      `qrun: task 44 is still running; this is a copy of its output so far`
- [x] For a queued job: `qrun: task 45 is still queued`. For a paused or stashed one the line is true too.
- [x] stdout does not change: the bare path, or with `--print` the exact bytes. The exit code does not change either.
- [x] A job that has ended gets neither line, collected or not.
- [x] A job that ends while `log` runs is not called running beside its full output, or the doc says why that can happen.
- [x] `docs/features/log.md` describes it, and names a test for each statement that fails on the commit before the change.

## Notes

- `docs/research/2026-12-26-a-day-with-only-the-readme.md`, part 5.
- `docs/knowledge.md`, "Tell an agent, or a person, what they cannot see".
- That the README says it is a criterion of `2026-12-24-instructions-true-in-each-harness.md`, not of this ticket.

## Log

- 2026-12-26: filed from the human's yes to the ideas in the review pack of milestone 2.
- 2026-12-27, implementer: `log` prints the line on stderr, before stdout. It asks for the state a second time, after the copy is made.
  If the job has ended by then, the copy is made once more, with all of the output, and no line is printed. A job can still be called running for up to about
  300 ms after its end, because the daemon looks for finished jobs every 300 ms, or if it ends between that question and the print; `docs/features/log.md` ("A job that has not ended") says so, and that no test
  shows it. A failure to write the line changes no exit code (`docs/architecture.md`, "Exit codes").
  - New tests: `log_says_that_a_job_has_not_ended` (running, queued, paused, stashed, ended, collected; the bytes of stdout, the exit
    code, a stderr that is full) and `a_job_that_ends_while_log_runs_is_not_called_running`. Both, and the changed
    `the_other_commands_say_nothing_when_stdout_is_closed`, fail with `src/cmd.rs` of the commit before
    (`scripts/q run -g heavy -- target/old/debug/deps/integration-...` with the three names: 0 passed, 3 failed).
  - `scripts/q run -g heavy -- cargo test`: the first run had 1 failure, `inside_a_job_only_a_wait_for_itself_is_refused`. Its job calls
    `log` on itself, and the new line stood in the output that the test compares. It now drops the stderr of that call, as
    the calls around it do. Second run: exit 0, integration 226 passed, 0 failed.
  - `cargo build`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check`: pass.
  - By hand, with a `QRUN_HOME` of its own: both lines as in the criteria, with and without `--print`, exit 0. That daemon is stopped.
- 2026-12-27, implementer: rebased onto `main` with the Gemini CLI ticket in it. The line now goes through its
  `out::stderr_unless_blocked`, so a stderr that nobody reads does not hold up the log; `log_says_that_a_job_has_not_ended` tries that too.
  On the rebased branch: `scripts/q run -g heavy -- cargo test` exit 0, no failure; build, clippy and fmt pass.
- 2026-12-27, merger: closed. `log` prints on stderr that a job is still running or queued; stdout and exit code are unchanged. The reviewer approved with one
  correction to the docs, made on the branch. On the branch rebased onto `main`: `cargo build`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check`
  and `cargo test --no-run` exit 0; `scripts/q run -g heavy -- cargo test` exit 0 (integration 231 passed); on Linux (OrbStack) clippy and `cargo test` exit 0
  (integration 230 passed).
