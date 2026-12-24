---
title: Add a script that shows two jobs overlapping without qrun and not with it
status: done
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
- 2026-12-24: back from review. Reasons to address, and what was done:
  1. *Cut-off output (`| head -5`) leaves the daemon and its launchd job behind: the line that
     could not be written ends up in the next `$(...)`, so pid and label are garbage.* `clean()`
     now starts with `exec >/dev/null; echo`, reads the pid with `read` and not `$(...)`, and
     gives it to `kill` only if it is digits and nothing else, not starting with 0. SIGPIPE is
     trapped like the other signals. With a stub for `kill`: empty, `direct 1  15:11`, `-1`, `0`,
     `12 34` and `12x` never reach it, `4242` does.
     One-core copy, `| head -N` for N = 1 to 7, with `/bin/dash`, and with SIGPIPE ignored: no
     directory and no launchd job left each time. The old script in the same harness left its
     launchd job. The real script, `| head -5`, through `scripts/q run -g heavy --`:
     `launchctl list` before and after shows no new `dev.qrun.daemon.*`, no directory left.
  2. *`qrun cancel` leaves everything behind and cannot be caught.* The header says how to stop
     the script with SIGTERM and how to clean up after a hard end. Both tried on a queued
     one-core copy in its qrun phase: SIGTERM leaves nothing (exit 1); after `qrun cancel` (exit
     137) the steps of the header leave nothing. The steps wait for the runs to end first: a
     `qrun run` that still waits starts the daemon again.
  3. *Without `%N`, an overlap under 1 s can count as none.* The verdict no longer comes from the
     times: each run keeps a file while it runs, and looks for the other's file at its start. The
     output says so when the times are whole seconds. A stand-in qrun that lets runs of under a
     second overlap, with such a `date`: "overlapped" and exit 1 in 6 of 6 runs, also where start
     and end are the same second. The verdict lines no longer give the length of the overlap.
  - Full demo, through the queue: exit 0; alone 3.0s, direct 5.7s and 5.8s, qrun 2.9s and 3.0s.
  - `cargo build`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check`: pass.
    `scripts/q run -g heavy -- cargo test`: 70 and 6 passed, 0 failed.
- 2026-12-24 (merger): closed. `scripts/overlap-demo.sh` shows two jobs overlapping without qrun and not with it, and `scripts/q` passes on all that the nested `qrun` prints. Review verdict: approve, no follow-ups, in the second review (the first rejected it). The reviewer did not run the header's steps for stopping the demo and for cleaning up after a hard end, nor a `date` without `%N`; the first two rest on the implementer's log, the last on reading. Not run on Linux. After rebase onto `main`: `cargo build`, exit 0; `scripts/q run -g heavy -- cargo test`, `qrun: task 39 ok (exit 0), waited 0.1s, ran 32s`; `cargo clippy --all-targets -- -D warnings && cargo fmt --check`, exit 0.
