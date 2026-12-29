---
title: Give the test of codes in names a job that lasts
status: done
milestone: 3. Released
priority: P1
area: tests
created: 2026-12-29
raised-by: agent
owner: loop-implementer
branch: 2026-12-29-a-script-on-standard-input-never-runs
rejections: 0
---

## Problem

`no_code_in_a_name_or_a_command_reaches_the_terminal` in `tests/integration.rs` queues `sleep 60 CODES` and then expects it in `status` and `status --json`.
But `sleep` refuses its second argument and ends at once, on Linux and on macOS: `sleep: invalid time interval 'x'`, exit 1. The job is
gone from `status --json` about 0.6 s after it was queued (tried on Ubuntu 24.04), and under load the test is slower than that. Seen on 2026-12-29 in full suites, with
other agents at work: once on Linux (one run of two), once on macOS (the first run there).

```
tests/integration.rs:2094 (Linux):  left: Null   right: "g\u{1b}[31m\u{7f}\u{9b}2J\tz"
tests/integration.rs:2057 (macOS):  "qrun: saved result of task 0 ...: sleep 60 ' [31m  2J z'\nqrun: 3 lines\nsleep: invalid time interval: ...
```

P1, because it holds up every merge while the machine is busy. A release waits for tests that fail by themselves, and nobody can tell such a failure from a real one.

## Acceptance criteria

- [x] The job of the test lasts until the test cancels it, on both systems, for example `sh -c 'sleep 60' CODES`.
- [x] What the test shows about the command in the table and in the saved result stays shown.
- [x] No other test in the file queues a `sleep` with a second argument.

## Notes

- Found while working on `2026-12-29-a-script-on-standard-input-never-runs.md`, whose change has nothing to do with it.

## Log
- 2026-12-29: failed in both full runs on macOS (load average above 120), so no suite could pass. Fixed on the branch `2026-12-29-a-script-on-standard-input-never-runs`, in a commit of its own
  ("Give the test of codes in names a job that lasts"): `sh -c 'sleep 60' CODES`. No other test queues such a `sleep`. This ticket can be closed when that branch lands.
- 2026-12-29: closed after the review of that branch. Commit b6c3fcc meets it: the test passed alone and in the full suite on macOS (task 1378). Its first run on Linux is the merger's.
