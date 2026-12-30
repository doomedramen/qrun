---
title: Start a worktree with a copy of the build of main
status: open
milestone: 4. After the release
priority: P3
area: tests
created: 2026-12-30
raised-by: agent
owner: unassigned
branch:
rejections: 0
---

## Problem

Each worktree builds everything from nothing, dependencies too: 2 min 32 s with two jobs on a busy machine (measured once, 2026-12-30), and 1.2 to 1.8 GB for each. Five were there at once, beside 2.4 GB in the main checkout, on a disk that is 88% full
([finding](../../docs/research/2026-12-30-tune-up.md)). Nearly every ticket, research turn and hunt has a worktree.

On APFS `cp -c -R` copies a folder without using space until a file changes. A copy of `target/debug` of the main checkout could spare the build of the dependencies. **Not tried**: cargo may still take them for stale.

## Acceptance criteria

- [ ] The log has the time and the space (`df` before and after, because `du` counts shared blocks twice) of the first `cargo test --no-run` in a new worktree, without and with the copy, and which crates were built again.
- [ ] If it saves at least a minute: a script in `scripts/` or an entry in `.loop/local.md` that the human has agreed to makes it the usual way, and says what happens when the main checkout is being built at that moment. If not, the ticket is closed with the numbers.
- [ ] The test programs in the new worktree start the `qrun` of that worktree, not that of the main checkout (`CARGO_BIN_EXE_qrun`). Shown, not concluded.
- [ ] `target/debug` of the main checkout does not grow for ever: something says when it is cleared.

## Log

- 2026-12-30: filed by the tune-up.
