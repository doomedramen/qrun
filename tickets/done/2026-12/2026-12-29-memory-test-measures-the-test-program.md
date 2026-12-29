---
title: Have the test for the memory of qrun measure qrun, also on a busy machine
status: done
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

- [x] It is known what the 21,958,656 bytes were: a trial shows the cause, or the log says what was ruled out.
- [x] The test measures qrun alone, on Linux and on macOS, whatever else the test program holds.
- [x] It still fails when a log of 40 MB is held in memory.
- [x] If qrun itself was the one that used more, that is fixed and not the test.

## Log

- 2026-12-29: filed and claimed by the orchestrator, after the merge of the research turn stopped at it.
- 2026-12-29, implementer. **The number was the test program's, not qrun's.** Linux keeps `ru_maxrss` across `exec`, and a forked child begins with
  what its parent holds.
  - A small program that holds N MB, starts `true` and reads `ru_maxrss` of it with `wait4`. Linux (7.3.7, aarch64): 0 MB held gives 1.7 MB, 60 MB held gives
    61.8 MB, and the same with `fork` in place of `posix_spawn` (1.0 and 60.8 MB). macOS: 0.95 MB in every case, so the fault exists on Linux only.
  - The old test on Linux, alone: `wait 2` had 11.8 MB, the most was 13.7 MB (`run`). With 14 MB more in the test program all eight commands had the same
    15.3 MB, and with 60 MB more the first one failed with 61.4 MB.
  - The test program of another agent's full suite on Linux, read from `/proc/PID/status` while it ran: 21,016, 21,556 and 21,972 kB at three looks 8 seconds
    apart, and 22,652 kB at most. The number that failed is 21,444 kB. The load average was 4 then, so a busy machine is not needed: it only matters
    at which moment of the suite this test starts its commands.
- 2026-12-29, implementer. Changed: `a_log_is_never_held_in_memory` runs itself again in a process of its own, as other tests here do, and measures there.
  No file in `src/` changed, and no doc describes how the test measures. Evidence, each with
  `cargo test --test integration a_log_is_never_held_in_memory -- --exact`:
  - Linux: passes, 4 times of 4, one of them with the 60 MB below. The new process holds 4.6 MB at most when it begins, less than any qrun (11.7 to 13.7 MB), so the number is qrun's. With
    60 MB more in the outer test program the numbers stay the same (11.7 to 13.7 MB).
  - Linux, with the log read into memory by `Tail::of`: `["wait", "--tail", "99999999", "0"] had 52461568 bytes`. With `log --print` reading it in one
    piece: `["log", "--print", "0"] had 51683328 bytes`.
  - macOS: passes, 2 times of 2. With the same two faults: `["wait", "--tail", "99999999", "0"] had 52838400 bytes` and
    `["log", "--print", "0"] had 51298304 bytes`.
  - `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check` on macOS: clean.
  - **Not run: the full suite, on neither system**, because the machine was overloaded and the orchestrator said so. The merger runs both.
- 2026-12-29: closed by the merger. Merged: the test for the memory of qrun measures it in a process of its own. Review: approve. Evidence on the stack (c6b675c): `cargo build`, `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check` exit 0; Mac task 1368 (group `qrun-mac`) and Linux task 1369 (group `qrun-linux`, clippy first), `cargo test`, both exit 0.
