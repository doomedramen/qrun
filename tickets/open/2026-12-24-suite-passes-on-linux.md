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
- [ ] When the daemon ends, by itself after 10 idle minutes or by a signal, what a finished job left running
      stays, as on macOS (systemd's default `KillMode` would kill it; `KillMode=process` does not), or
      `docs/features/daemon.md` says that Linux differs.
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
- 2026-12-24 (orchestrator): the first CI run on `main` (`gh run view 51626061519 --log-failed`, commit
  fc0005c) builds on Linux and passes 70 of 76 integration tests. The same six fail with and without a
  user manager. One is the test's own fault on every system (`2026-12-24-mac-test-red-on-github.md`). The
  other five are the crash tests:
  - `a_job_is_ended_before_the_next_one_starts_after_a_crash` and `the_next_command_ends_what_a_crash_left`:
    3 processes of the job are still there when the next one starts, so the protection itself may not work
    on Linux;
  - `a_job_is_ended_after_a_panic_of_the_daemon`: the test finds no process of the job at all;
  - `a_process_of_somebody_else_is_never_ended`: `NotFound` at tests/integration.rs:1304;
  - `what_a_finished_job_left_behind_does_not_hold_up_the_next_daemon`: 0 processes left, 1 expected (see
    the note on `KillMode`).
