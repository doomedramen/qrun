---
title: Keep the tests of scripts/q from failing with "Text file busy" on Linux
status: done
milestone: 2. Hardened
priority: P2
area: tests
created: 2026-12-24
raised-by: agent
owner: loop-implementer
branch: 2026-12-24-text-file-busy-in-the-tests-of-q
rejections: 0
---

## Problem

On Linux a test in `tests/q.rs` now and then fails with `Text file busy` (`ETXTBSY`), so the CI can turn red
without a fault. Seen in `the_built_qrun_comes_before_the_installed_one`, at the `unwrap` of `r.q().output()`.
In 200 runs of the test program 2 failed this way; in 200 runs with `--test-threads=1` none did.

The likely cause (concluded, not traced): a test writes a script and starts it. While it writes, another test
in the same program starts a child, which holds the open file until its own `exec`. Linux does not run a file that
somebody has open for writing.

## Acceptance criteria

- [x] 1000 runs of the program of `tests/q.rs` on Linux, with the usual number of threads, have no failure.
- [x] The tests still check the same.

## Notes

- Possible: a lock in the tests around writing a script and around starting a child, or a script that is
  written by a child (`sh -c 'cat >FILE'`), as `other_build` in `tests/integration.rs` does with `cp`.

## Log

- 2026-12-24: filed from `2026-12-24-say-when-a-sandbox-blocks-qrun.md`.
- 2026-12-25: implemented, in `tests/q.rs` only. A shell now writes every file that a test starts (the
  stand-ins, and the copies of `scripts/q`), through a new helper `Repo::sh`, so the test process never has
  one open for writing. The tests themselves and what they assert are unchanged. No doc describes how the
  tests write these files, so no doc changed.
  - On Linux (`qrun-linux`, Ubuntu, 9 cores, usual number of threads), the compiled program of `tests/q.rs`,
    one run after another, in one queued job (`scripts/q run -g heavy -- orb -m qrun-linux ...`, task 390, exit 0):
    old code 1000 runs, 4 failed, all 4 with `Text file busy`, once in each of the four tests (12 s);
    new code 2000 runs, 0 failed (34 s).
  - Looked at `tests/integration.rs`, nothing to change: `other_build` already writes through a shell; the
    `pueue` and `pueued` scripts in `the_pueue_program_is_not_used` must never be started; the
    copied `qrun` in `only_a_daemon_that_has_ended_is_replaced` is in a module for macOS only.
  - Checks on the Mac: `cargo build`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check` and
    `cargo run -- status` exit 0; `scripts/q run -g heavy -- cargo test` exit 0 (task 393; 155 integration
    tests and 4 of `tests/q.rs` passed).
- 2026-12-25: closed by the merger. Review: approved. Change: in `tests/q.rs` a shell writes every file that a test
  starts. Evidence on the branch rebased onto `main`: `cargo build`, `cargo clippy --all-targets -- -D warnings`,
  `cargo fmt --check` and `cargo run -- status` exit 0; `scripts/q run -g heavy -- cargo test` exit 0 (task 404;
  157 integration tests and 4 of `tests/q.rs` passed).
