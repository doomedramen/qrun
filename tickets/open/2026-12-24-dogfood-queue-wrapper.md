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
blocked-by: 2026-12-24-daemon-reduced-priority.md
---

## Problem

The human wants the project to dogfood: the loop's heavy commands go through the `qrun`
built from `main` when it works, and through the globally installed tool when it does not
(`docs/decisions/2026-12-24-dogfood-the-queue.md`). Today `.loop/config.toml` names the
installed `agentq`.

qrun has a daemon of its own, which knows nothing of the jobs in agentq's queue. As long
as other projects on the machine use agentq, the loop's jobs have to hold a place there
too, or heavy jobs would overlap.

## Acceptance criteria

- [ ] `scripts/q run ARGS...` is a POSIX shell script that prints nothing of its own. The
      output and the exit code are those of the tool it runs.
- [ ] It finds the main checkout from any worktree (the parent of
      `git rev-parse --git-common-dir`). The built binary is `target/release/qrun`
      there. It is usable if it exists and its `--version` exits 0. `QRUN_DOGFOOD=0`
      makes it count as not usable.
- [ ] With `qrun` on `PATH`: it runs the built binary if usable, otherwise that `qrun`.
      Both talk to the same daemon.
- [ ] With only `agentq` on `PATH`: it runs the built binary inside agentq's queue if
      usable (`agentq run -g heavy -- BUILT run ARGS...`), otherwise `agentq run ARGS...`.
- [ ] With neither: the built binary if usable, otherwise one line on stderr, exit 125.
- [ ] A test covers each case with stand-in binaries in a temporary directory.
- [ ] `.loop/config.toml`: `prefix = "scripts/q run -g heavy --"`. `queue` stays
      `"agentq"` until the loop's templates know the new name.
- [ ] `docs/architecture.md` describes the script under "Dogfooding" and links the
      decision.

## Notes

`.loop/local.md` holds the loop's side of this (the merger builds `main` in release mode
after each merge). The prefix is run from a worktree, so `scripts/q` is found relative
to the root of the worktree.

## Log

- 2026-12-24: filed.
- 2026-12-24: rewritten for the built-in daemon, which agentq's queue does not know about.
