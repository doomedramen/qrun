---
title: Start the daemon once more when the new one dies before it has answered
status: open
milestone: 4. After the release
priority: P3
area: daemon
created: 2026-12-29
raised-by: agent
owner: unassigned
branch:
rejections: 0
---

## Problem

If a new daemon is killed (`kill -9`, out of memory) before it has answered, the command that launched it on macOS waits 10 seconds and ends with exit 125 (2 before 2026-12-30), `no answer in 10s: cannot connect to ...: Connection refused`. If it dies between its first answer and the resuming of the paused
groups, the command ends at once with `failed to fill whole buffer`. The next command works.

Seen in 2 of 30 commands while the daemon was killed 22 times, every 0.1 to 1.5 s; 0 of 370 with 1.5 to 4 s between the kills. Both jobs ran, once.

## Acceptance criteria

- [ ] A command whose daemon has died without a reason in its log launches one more, once, if the system no longer has a process for it. Never two daemons, and no loop.
- [ ] A test for the case before the first answer.

## Notes

- `launch_and_wait` (`launched` is never taken back) and `ensure_for_job` in `src/daemon.rs`; `retry` in `src/cmd.rs` calls the error of `ensure` final.
- Same function as `2026-12-28-macos-does-not-say-that-the-program-is-gone.md` and `2026-12-29-an-empty-secret-closes-the-queue-for-good.md`.

## Log

- 2026-12-29: filed from the bug hunt before the first release (`docs/research/2026-12-29-bug-hunt-before-the-first-release.md`).
