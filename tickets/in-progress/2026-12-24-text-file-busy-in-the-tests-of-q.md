---
title: Keep the tests of scripts/q from failing with "Text file busy" on Linux
status: in-progress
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

- [ ] 1000 runs of the program of `tests/q.rs` on Linux, with the usual number of threads, have no failure.
- [ ] The tests still check the same.

## Notes

- Possible: a lock in the tests around writing a script and around starting a child, or a script that is
  written by a child (`sh -c 'cat >FILE'`), as `other_build` in `tests/integration.rs` does with `cp`.

## Log

- 2026-12-24: filed from `2026-12-24-say-when-a-sandbox-blocks-qrun.md`.
