---
title: Compare a job with a shell that has no extra files open
status: done
milestone: 2. Hardened
priority: P1
area: tests
created: 2026-12-24
raised-by: agent
owner: loop-implementer
branch: 2026-12-24-mac-test-red-on-github
rejections: 0
---

## Problem

The first CI run on `main` (`gh run view 51626061519 --log-failed`, commit fc0005c) is red on macOS
because of one test, `a_job_does_not_notice_that_it_is_recorded` in `tests/integration.rs`. It compares
the output of a job with that of a shell that the test starts itself. All is equal but the count of
`ls /dev/fd | wc -l`: 5 in the job and 9 in the test's own shell. On Linux it is 4 and 6, in both jobs.

So the job is as it should be, and the reference is not: `cargo test` on GitHub's machine has files
open that a child inherits, and the test's own shell gets them. The daemon does not have them. The same
would happen to anybody who runs the tests from a program that leaves files open.

## Acceptance criteria

- [x] The test passes also when the test program itself was started with extra files open that a child
      inherits, for example `cargo test ... 7</dev/null 8</dev/null`. Before the change that command
      fails; the log shows both.
- [x] The test still fails if the way qrun starts a job leaves a file open in it, or adds something to
      its environment or its command line. The log shows it for an extra open file.
- [x] Nothing in `src/` changes.
- [x] When the test fails because of the environment, it names the variables that differ and prints no
      value of any variable.
- [x] After the merge the macOS job of the CI on `main` is green. The implementer cannot see that; the
      log names it as the one open point.

## Notes

- `2026-12-24-suite-passes-on-linux.md` lists the other five tests that fail on Linux.

## Log

- 2026-12-24: filed by the orchestrator from the first CI run.
- 2026-12-24: finished by the implementer. Only the test's own shell changed, in `tests/integration.rs`:
  before it starts, every inherited file from number 3 on is marked to be closed at the start. No doc
  describes this test, so none changes. All on macOS; "one test" is
  `cargo test --test integration a_job_does_not_notice`.
  - Before, one test: ok. With `7</dev/null 8</dev/null` after it: FAILED, 5 files in the job and 7 in
    the test's shell.
  - After, one test: ok. With `7</dev/null 8</dev/null`: ok.
  - Temporary faults in the last line of the script in `shell_command` (`src/jobs.rs`), each reverted,
    one test after each: with `5</dev/null` added FAILED, 6 files in the job and 5 in the shell; with a
    variable added to the environment FAILED; with an argument added to the command line FAILED.
  - `git diff main...HEAD -- src` is empty.
  - `cargo build`: ok. `cargo clippy --all-targets -- -D warnings && cargo fmt --check`: ok.
    `scripts/q run -g heavy -- cargo test`: exit 0, 88 passed in `integration`, 6 in `q`.
  - Open: whether the macOS job of the CI on `main` is green shows only after the merge and the push.
    The last criterion stays unticked until then. Linux was not run either.
- 2026-12-24: criterion on the environment added by the orchestrator, and done. The test used to print the
  whole environment, twice, when it failed. Now the job and the test's shell write their variables to a
  file, so that no output holds them, and the test compares the two files and names what differs.
  - One failing run, with `QRUN_CANARY=canary-given-4711` set for `cargo test` and a temporary fault in
    `shell_command` that sets `QRUN_CANARY` and `QRUN_EXTRA` to `canary-changed-4712` in the job: FAILED
    with `variables that differ: {"QRUN_CANARY", "QRUN_EXTRA"}`. Neither value is in the output. Of all
    variables with 8 characters or more, only the values of `HOME` and `PWD` are in it, as parts of the
    path that cargo prints when it compiles.
  - Again with the changed test: ok without and with `7</dev/null 8</dev/null`; FAILED with an extra open
    file in the job and with an extra argument, also without a value in the output. Faults reverted,
    `git diff main...HEAD -- src` is empty.
  - Other tests: none prints the environment, by a search through `tests/` and the tests in `src/`. Two
    more used `std::env::vars()`, which prints a value that is not UTF-8 when it panics on it. They and
    this test now use `own_variables`, which leaves such a variable out, as qrun does.
  - `cargo build`: ok. `cargo clippy --all-targets -- -D warnings && cargo fmt --check`: ok.
    `scripts/q run -g heavy -- cargo test`: exit 0, 88 passed in `integration`, 6 in `q`.
- 2026-12-24: closed by the merger. The test now compares a job with a shell that has no extra files open,
  and no test prints the environment. Review verdict: approve, no follow-ups. After rebasing onto `main`
  (with `2026-12-24-closed-pipe-exit-code`): `cargo build`, `cargo clippy --all-targets -- -D warnings`,
  `cargo fmt --check`, `cargo run -- status` exit 0; `scripts/q run -g heavy -- cargo test` exit 0
  (93 integration tests and 6 of `tests/q.rs` passed). The last criterion (the macOS job on GitHub is green)
  is left unticked: the orchestrator checks it after the push.
- 2026-12-24: the macOS job is green on `main` at ca2a792 (run 51628826580), the first time. Ticked by the orchestrator.
