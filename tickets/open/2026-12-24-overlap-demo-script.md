---
title: Add a script that shows two jobs overlapping without qrun and not with it
status: open
milestone: 1. Agreed behaviour
priority: P2
area: tests
created: 2026-12-24
raised-by: agent
owner: unassigned
branch:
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

## Notes

Dedupe: two identical commands in one directory and group become one job. The two
qrun runs must differ, for example by an argument.

`docs/goals.md` ("The goal": the benchmark case). The script is evidence for the
review pack, not a test in `cargo test`.

## Log

- 2026-12-24: filed.
