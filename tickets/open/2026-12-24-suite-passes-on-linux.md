---
title: Make the built-in daemon and the test suite work on Linux
status: open
milestone: 2. Hardened
priority: P1
area: daemon
created: 2026-12-24
raised-by: agent
owner: unassigned
branch:
rejections: 0
blocked-by: 2026-12-24-ci-on-github.md, 2026-12-24-how-agents-run-linux.md
---

## Problem

The milestone asks that the built-in daemon works on Linux, with and without systemd, also after a
crash. The code for it (`Way::Systemd` and `Way::Detached` in `src/launch.rs`, the second `platform` in
`src/jobs.rs`) was written on a Mac and never run.

## Acceptance criteria

- [ ] All tests pass on Linux with a systemd user manager and without one, as a normal user. Faults are
      fixed in qrun, or in a test where the test assumes macOS; no test is taken out for Linux without a
      reason in the log.
- [ ] The crash tests (`a_job_is_ended_before_the_next_one_starts_after_a_crash` and those after it) pass
      in both cases. If they show that systemd ends more than qrun would, `docs/features/daemon.md`
      ("After a crash") says so.
- [ ] A test for Linux shows, for each way of launching, what `mod launchd` shows for macOS where it
      applies: a job does not get the caller's nice value and limits (with the exception that
      `docs/features/daemon.md` names), and each `QRUN_HOME` has its own daemon.
- [ ] In a container without systemd, a job submitted by one `docker exec` finishes after that command
      has ended, and a second `docker exec` gets its result.
- [ ] `scripts/overlap-demo.sh` exits 0 on Linux. Its output is in the log.
- [ ] After the merge, the run of the CI on `main` is green on all jobs. The implementer cannot see that;
      the log names it as the one open point, and a red run is a new `P1` ticket.

## Notes

- Start with the first CI run on `main` (`gh run view ID --log-failed`): it lists what fails.
- `docs/features/daemon.md`, `docs/decisions/2026-12-24-end-jobs-of-a-dead-daemon.md` ("Consequences",
  Linux), `docs/decisions/2026-12-24-launch-details.md`.
- When systemd's unit ends, it kills every process in it, by its default `KillMode`. That would include
  what a finished job left behind, which qrun leaves alone on macOS
  (`what_a_finished_job_left_behind_does_not_hold_up_the_next_daemon`). Read, not run.
- How to run something on Linux is the answer in `2026-12-24-how-agents-run-linux.md`.

## Log

- 2026-12-24: filed in the plan of milestone 2.
