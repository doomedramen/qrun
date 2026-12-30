---
title: Print the whole report also to a stdout that does not block
status: open
milestone: 4. After the release
priority: P3
area: cli
created: 2026-12-29
raised-by: agent
owner: unassigned
branch:
rejections: 0
---

## Problem

If stdout has `O_NONBLOCK`, which another process that shares it can set, and its reader is slow, qrun stops at the first full pipe: `qrun: cannot write to stdout: Resource temporarily unavailable`. The rest of the report is lost, the result line included; `run` and `wait` keep the
job's exit code, `log --print` ends with 125.

Two hunters: a pipe whose reader starts after 3 to 4 s, with output of more than a pipe holds (`--tail 100000`, `log --print`): cut 7 of 7; a pseudo-terminal lost the default report whole, 1 of 1. P3: no harness that does this is known (node with `stdio: "inherit"` did not, 17 calls).

## Acceptance criteria

- [ ] On `WouldBlock`, `write` in `src/out.rs` waits until the output can be written (`poll` for `POLLOUT`) and goes on where it stopped. Nothing is printed twice.
- [ ] `stderr_unless_blocked` still never waits.
- [ ] A test with a pipe that does not block and a late reader fails without the change.

## Notes

- Only `src/out.rs`. `write_all` does not say how much it has written, so the loop has to call `write`.

## Log

- 2026-12-29: filed from the bug hunt before the first release (`docs/research/2026-12-29-bug-hunt-before-the-first-release.md`).
