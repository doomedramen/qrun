---
title: Start the next daemon although a job's program was held in its start when the last one died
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

macOS can hold up the start of a program, and a signal to it arrives only when the start is over
([decision](../../docs/decisions/2026-12-29-the-list-of-processes-on-macos-waits-for-none-of-them.md), point 6). If the daemon dies while a job is starting such a program, the next
`qrun run` ends with exit 125 (2 before 2026-12-30) and `cannot end process group N, a job of a daemon that died; no job starts before it is gone`, although the group is gone moments later. Seen in 3 of 3
tries, and in 2 of 2 with the installed qrun from before that change, so it is not new. Another try works.

The place is `Left::end_jobs` in `src/jobs.rs`, for the jobs with `hold`.

## Acceptance criteria

- [ ] `run` starts its job if what was held up is gone within a short, documented time after the 3 seconds, and nothing of the old job is left then, stopped or running.
- [ ] What really cannot be ended still blocks, with the same line and exit 125.
- [ ] A test fails without the change and does not depend on load (`SlowStart` in `src/jobs.rs` holds up a real start).

## Notes

- The second look that finished jobs get (`still_there`) is not enough: what a job with `hold` was found by can be left, stopped, so `end` has to run again.
- [What happens after a crash](../../docs/features/daemon.md).

## Log

- 2026-12-29: filed from the review of `2026-12-29-a-slow-start-of-any-program-silences-the-daemon`.
