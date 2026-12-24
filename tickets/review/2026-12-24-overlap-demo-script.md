---
title: Add a script that shows two jobs overlapping without qrun and not with it
status: review
milestone: 1. Agreed behaviour
priority: P2
area: tests
created: 2026-12-24
raised-by: agent
owner: loop-implementer
branch: 2026-12-24-overlap-demo-script
rejections: 1
blocked-by: 2026-12-24-daemon-reduced-priority.md, 2026-12-24-typed-pueue-client.md
---

## Problem

Every milestone review is shown the overlap demo (`ROADMAP.md`, "Shown by"): two
benchmark runs started at the same moment through qrun run one after the other,
beside the same two started directly and overlapping. Nothing produces it yet.

## Acceptance criteria

- [x] `scripts/overlap-demo.sh` runs a timed CPU job (a few seconds, no dependencies
      beyond a POSIX shell and the built `qrun`) twice at once directly, then twice
      at once through `qrun run` with a private `QRUN_HOME` and
      `QRUN_CONFIG`, so that a limit set by the user does not count. The script stops that
      daemon and removes the directory at the end, also when it fails. The machine's own
      queue is not touched.
- [x] It prints, for each of the four runs, start time, end time and duration, then
      one line each for "direct" and "qrun" saying whether the two runs overlapped.
      At most 20 lines in all.
- [x] It exits 0 only if the direct runs overlapped and the qrun runs did not.
- [x] It works on macOS with no setup, and uses nothing that Linux lacks. It is run on
      Linux in milestone 2.
- [x] `docs/architecture.md` names the script and what it is for.
- [x] `scripts/q` passes on all that the inner qrun prints: for a job of 200 lines, `qrun: queued task N` and `qrun: last 60 of 200 lines` are in the output, and with `--tail 100` so are 100 lines of the job. Today the outer agentq cuts them off. `docs/architecture.md` ("Dogfooding") says that the full log is the one named in the `qrun: task` line; agentq's log holds only what qrun printed.
- [x] `.loop/local.md` and `docs/architecture.md` say where the id for `qrun cancel` comes from while a nested job runs: the built `qrun status`, or the file that `agentq log ID` names. The id that agentq prints is a different number: `qrun cancel` with it answers `no task N`, or hits another job if the numbers happen to match.

## Notes

Dedupe: two identical commands in one directory and group become one job. The two
qrun runs must differ, for example by an argument.

`docs/goals.md` ("The goal": the benchmark case). The script is evidence for the
review pack, not a test in `cargo test`.

## Log

- 2026-12-24: filed.
- 2026-12-24: two criteria added (what `scripts/q` passes on, and the id for `qrun cancel`), from the review of `2026-12-24-dogfood-queue-wrapper`.
- 2026-12-24: implemented. `scripts/overlap-demo.sh` finds a count that takes the machine 2 to 4
  seconds with one loop per core, then runs it twice at once directly and through the built
  `qrun` (or the one named as its argument). `scripts/q` gives agentq `--tail 1000000`. Evidence,
  all on macOS through `scripts/q run -g heavy --`:
  - `scripts/overlap-demo.sh`: exit 0, 8 lines:

    ```
    One run keeps all 10 cores busy. Alone it takes 2.7s.
    run       start         end           duration
    direct 1  14:55:23.437  14:55:28.944  5.5s
    direct 2  14:55:23.437  14:55:28.896  5.4s
    qrun 1    14:55:32.386  14:55:35.205  2.8s
    qrun 2    14:55:29.336  14:55:32.177  2.8s
    direct: the two runs overlapped for 5.4s
    qrun: the two runs did not overlap
    ```
  - Failure paths, each leaving no directory, no process and no launchd job: a stand-in qrun
    that lets the jobs overlap (exit 1, "overlapped for 5.4s"), one that fails (exit 1, its
    message shown), none at all (exit 1), SIGTERM in the direct and in the qrun phase (exit 1).
  - The same script under `/bin/dash`, and with a `date` that lacks `%N` (whole seconds): exit 0.
    Not run on Linux; that is milestone 2.
  - `scripts/q` with a job of 200 lines: `qrun: queued task 2`, `qrun: last 60 of 200 lines` and
    60 lines of the job; with `--tail 100`, 100 lines.
  - Id of a nested job: agentq printed 323, `qrun status` and the file of `agentq log 323` both
    gave 8. `qrun cancel 323`: `no task 323`. `qrun cancel 8` ended the job and `scripts/q`.
  - `cargo build`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check`: pass.
    `scripts/q run -g heavy -- cargo test`: 62 and 6 passed, 0 failed.
  - My first edits went into the main checkout by mistake (`scripts/q`, `tests/q.rs`, the new
    script). They were moved here and `main` restored to clean. Only `cargo build --release` ran there meanwhile (up to date, no rebuild).
