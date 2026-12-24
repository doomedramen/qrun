---
title: Add a script that shows two jobs overlapping without qrun and not with it
status: in-progress
milestone: 1. Agreed behaviour
priority: P2
area: tests
created: 2026-12-24
raised-by: agent
owner: loop-implementer
branch: 2026-12-24-overlap-demo-script
rejections: 0
blocked-by: 2026-12-24-daemon-reduced-priority.md, 2026-12-24-typed-pueue-client.md
---

## Problem

Every milestone review is shown the overlap demo (`ROADMAP.md`, "Shown by"): two
benchmark runs started at the same moment through qrun run one after the other,
beside the same two started directly and overlapping. Nothing produces it yet.

## Acceptance criteria

- [ ] `scripts/overlap-demo.sh` runs a timed CPU job (a few seconds, no dependencies
      beyond a POSIX shell and the built `qrun`) twice at once directly, then twice
      at once through `qrun run` with a private `QRUN_HOME` and
      `QRUN_CONFIG`, so that a limit set by the user does not count. The script stops that
      daemon and removes the directory at the end, also when it fails. The machine's own
      queue is not touched.
- [ ] It prints, for each of the four runs, start time, end time and duration, then
      one line each for "direct" and "qrun" saying whether the two runs overlapped.
      At most 20 lines in all.
- [ ] It exits 0 only if the direct runs overlapped and the qrun runs did not.
- [ ] It works on macOS with no setup, and uses nothing that Linux lacks. It is run on
      Linux in milestone 2.
- [ ] `docs/architecture.md` names the script and what it is for.
- [ ] `scripts/q` passes on all that the inner qrun prints: for a job of 200 lines, `qrun: queued task N` and `qrun: last 60 of 200 lines` are in the output, and with `--tail 100` so are 100 lines of the job. Today the outer agentq cuts them off. `docs/architecture.md` ("Dogfooding") says that the full log is the one named in the `qrun: task` line; agentq's log holds only what qrun printed.
- [ ] `.loop/local.md` and `docs/architecture.md` say where the id for `qrun cancel` comes from while a nested job runs: the built `qrun status`, or the file that `agentq log ID` names. The id that agentq prints is a different number: `qrun cancel` with it answers `no task N`, or hits another job if the numbers happen to match.

## Notes

Dedupe: two identical commands in one directory and group become one job. The two
qrun runs must differ, for example by an argument.

`docs/goals.md` ("The goal": the benchmark case). The script is evidence for the
review pack, not a test in `cargo test`.

## Log

- 2026-12-24: filed.
- 2026-12-24: two criteria added (what `scripts/q` passes on, and the id for `qrun cancel`), from the review of `2026-12-24-dogfood-queue-wrapper`.
