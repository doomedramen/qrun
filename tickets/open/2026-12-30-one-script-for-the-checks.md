---
title: Put the checks into one script that the loop and the CI call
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

The commands of the checks stand in `.loop/config.toml`, a second time in `.github/workflows/ci.yml`, and for Linux nowhere. Measured ([finding](../../docs/research/2026-12-30-tune-up.md)):

- The 116 full suites on Linux had about 99 different commands, each written by an agent: another folder, another way to copy the sources, another time limit. On 2026-12-29 9 of 21 passing ones began with a build from nothing, and 25 of their 64 minutes were builds, inside the queue.
- `cargo test` stops at the first test file with a failure. 39 of 53 failed suites stopped so, and the files after it were only seen by a second suite.
- Seven suites failed only in `tests/docs.rs`, which needs seconds alone. They had waited 82 minutes for their turn.

## Acceptance criteria

- [ ] One script in `scripts/` (plain `sh`, nothing new to install) runs each check by name: the docs test, build and lint, the full suite on the Mac, and lint and full suite on the machine `qrun-linux`.
- [ ] The full suites have a time limit and `--no-fail-fast`. The docs test runs before the queue is asked for a turn, so that a failure there costs no wait.
- [ ] The Linux run copies the sources of the worktree it is called in, also changes that are not committed, into the machine, and keeps one build folder there for the next run. It leaves nothing else behind. It keeps to `.loop/local.md`.
- [ ] `.loop/config.toml` and `ci.yml` call the script, so that no command stands in two places. `docs/checks.md` names it under "Commands live in"; `docs/architecture.md` ("CI") no longer says that the workflow repeats the commands.
- [ ] A failing check gives a failing exit code. Shown for each check with a fault put in on purpose.
- [ ] The log has the run time of the Linux suite with the kept build folder, beside the median of 2026-12-29 (173 s with builds, busy machine).

## Notes

- A justfile was considered: `just` is on this Mac, but not on `qrun-linux`, and the CI would have to install it. If the human wants one, it can call this script.
- The queue groups are asked about in `2026-12-30-write-down-how-the-loop-queues-and-lands.md`. Until that is answered, take the group from `.loop/config.toml`.

## Log

- 2026-12-30: filed by the tune-up.
