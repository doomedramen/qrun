---
title: Have the test for the memory of qrun measure qrun, also on a busy machine
status: in-progress
milestone: 3. Released
priority: P1
area: tests
created: 2026-12-29
raised-by: agent
owner: loop-implementer
branch: 2026-12-29-memory-test-measures-the-test-program
rejections: 0
---

## Problem

`a_log_is_never_held_in_memory` (`tests/integration.rs`) failed once on Linux, in the full suite for a branch that changes docs only: `["wait", "2"] had 21958656 bytes`, with a limit
of 20,000,000. The machine was very busy (load average above 300 on 10 cores). By hand `wait` uses about 8 MB for a log of 200 MB.

Suspected, not tried: `memory` reads `ru_maxrss` of the child. On Linux that number is kept across `exec`, so it can hold the size of the test program itself, which starts the child and
runs hundreds of tests at once in one process. P1 because it stops every merge when it fails.

## Acceptance criteria

- [ ] It is known what the 21,958,656 bytes were: a trial shows the cause, or the log says what was ruled out.
- [ ] The test measures qrun alone, on Linux and on macOS, whatever else the test program holds.
- [ ] It still fails when a log of 40 MB is held in memory.
- [ ] If qrun itself was the one that used more, that is fixed and not the test.

## Log

- 2026-12-29: filed and claimed by the orchestrator, after the merge of the research turn stopped at it.
