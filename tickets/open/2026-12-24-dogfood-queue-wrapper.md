---
title: Add scripts/q so the loop queues heavy commands through its own qrun
status: open
milestone: 1. Agreed behaviour
priority: P1
area: tests
created: 2026-12-24
raised-by: human
owner: unassigned
branch:
rejections: 0
blocked-by: 2026-12-24-rename-to-qrun.md
---

## Problem

The human wants the project to dogfood: the loop's heavy commands go through the
`qrun` built from `main` when it works, and through the globally installed tool when
it does not (`docs/decisions/2026-12-24-dogfood-the-queue.md`). Today
`.loop/config.toml` names the installed `agentq`.

## Acceptance criteria

- [ ] `scripts/q` is a POSIX shell script that passes all its arguments to the chosen
      binary with `exec` and prints nothing of its own, so output and exit code are
      the tool's.
- [ ] It finds the main checkout from any worktree (the parent of
      `git rev-parse --git-common-dir`) and uses `target/release/qrun` there if the
      file exists and `--version` exits 0.
- [ ] Otherwise it uses `qrun` on `PATH`, otherwise `agentq` on `PATH`. With none: one
      line on stderr, exit 125.
- [ ] `QRUN_DOGFOOD=0` skips the built binary.
- [ ] A shell test (run by `cargo test` or a script the test calls) covers: built
      binary present, absent, present but failing `--version`, and `QRUN_DOGFOOD=0`,
      using stand-in binaries in a temporary directory.
- [ ] `.loop/config.toml`: `prefix = "scripts/q run -g heavy --"`. `queue` stays
      `"agentq"` until the loop's templates know the new name.
- [ ] `docs/architecture.md` describes the script under "Testing" or a new
      "Dogfooding" heading and links the decision.

## Notes

`.loop/local.md` holds the loop-side rules (the merger builds `main` in release mode
after each merge). The prefix is run from a worktree, so `scripts/q` is found relative
to the worktree root.

## Log

- 2026-12-24: filed.
