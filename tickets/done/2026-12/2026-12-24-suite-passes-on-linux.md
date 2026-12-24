---
title: Make the built-in daemon and the test suite work on Linux
status: done
milestone: 2. Hardened
priority: P1
area: daemon
created: 2026-12-24
raised-by: agent
owner: loop-implementer
branch: 2026-12-24-suite-passes-on-linux
rejections: 0
blocked-by: 2026-12-24-ci-on-github.md
---

## Problem

The milestone asks that the built-in daemon works on Linux, with and without systemd, also after a
crash. The code for it (`Way::Systemd` and `Way::Detached` in `src/launch.rs`, the second `platform` in
`src/jobs.rs`) was written on a Mac and never run.

## Acceptance criteria

- [x] All tests pass on Linux with a systemd user manager and without one, as a normal user. Faults are
      fixed in qrun, or in a test where the test assumes macOS; no test is taken out for Linux without a
      reason in the log.
- [x] The crash tests (`a_job_is_ended_before_the_next_one_starts_after_a_crash` and those after it) pass
      in both cases. If they show that systemd ends more than qrun would, `docs/features/daemon.md`
      ("After a crash") says so.
- [x] A test for Linux shows, for each way of launching, what `mod launchd` shows for macOS where it
      applies: a job does not get the caller's nice value and limits (with the exception that
      `docs/features/daemon.md` names), and each `QRUN_HOME` has its own daemon.
- [x] In a container without systemd, a job submitted by one `docker exec` finishes after that command
      has ended, and a second `docker exec` gets its result.
- [x] When the daemon ends, by itself after 10 idle minutes or by a signal, a process that has left the
      process group of its job on purpose (`setsid`) stays, as on macOS (systemd's default `KillMode` would
      kill it; `KillMode=process` does not), or `docs/features/daemon.md` says that Linux differs. This is
      only about such processes: what stays in the process group is going to be ended with its job
      (`2026-12-24-end-what-a-finished-job-leaves.md`, which comes after this ticket).
- [x] `scripts/overlap-demo.sh` exits 0 on Linux. Its output is in the log.
- [x] After the merge, the run of the CI on `main` is green on all jobs. The implementer cannot see that;
      the log names it as the one open point, and a red run is a new `P1` ticket.

## Notes

- Start with the first CI run on `main` (`gh run view ID --log-failed`): it lists what fails.
- `docs/features/daemon.md`, `docs/decisions/2026-12-24-end-jobs-of-a-dead-daemon.md` ("Consequences",
  Linux), `docs/decisions/2026-12-24-launch-details.md`.
- When systemd's unit ends, it kills every process in it, by its default `KillMode`. That would include
  what a finished job left behind, which qrun leaves alone on macOS until
  `2026-12-24-end-what-a-finished-job-leaves.md` is built
  (`what_a_finished_job_left_behind_does_not_hold_up_the_next_daemon`). Read, not run. That test leaves a
  process in the job's process group. If you choose "Linux differs", let it leave one outside the group,
  or let it expect the difference.
- How to run something on Linux: the rule on OrbStack in `.loop/local.md`.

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
- 2026-12-24: the human allowed OrbStack, so this no longer waits for `2026-12-24-how-agents-run-linux.md`.
  The criterion on `KillMode` now concerns only what has left its job's process group: the human chose
  that the rest is ended with its job.
- 2026-12-24 (implementer): done on the branch. Tried in the OrbStack machine `qrun-linux` (Ubuntu 24.04, arm64,
  systemd 255, a normal user), with its user manager and without one (`XDG_RUNTIME_DIR` pointed to nothing).
  Before any change, `cargo test` there failed as in the CI, plus `a_daemon_that_fails_gives_its_reason`
  under systemd.
  - Fault of the tests: all five crash tests took `$$` for the process group of the job. The `sh` of Ubuntu
    (dash) starts the job's own `sh` as a child, so the group has another number and one more process. They
    ask `ps` for the group now. The protection itself works: all five then passed without a user
    manager, where of qrun only the soft limits below had changed.
  - Fault of qrun, under systemd: the end of the daemon killed what had left its job. `KillMode=process`
    now. The new test `what_has_left_its_job_outlives_the_daemon` (idle end, SIGTERM, SIGKILL) failed
    without it (`left: [] right: ["25498"]`) and passes with it.
  - Fault of qrun, under systemd: a daemon that failed at once was sometimes reported as "systemd does not
    start it: no reason given". The reason from its log comes first now; 40 of 40 starts gave it.
  - Fault of qrun, under systemd: one job that ran out of memory ended the daemon and all other jobs. Shown by
    hand with `MemoryMax=150M` on the unit and `tail /dev/zero` as the job: with systemd's default
    `OOMPolicy=stop` the job in another group was killed, too, and with `continue`, which qrun sets now, it
    ended well and the daemon was the same. Not in the suite: it needs a limit on the unit.
  - Fault of qrun, under systemd: the daemon ran in the home folder, because `--working-directory=/` does
    nothing in systemd 255. It is given as a property now (`linux::each_home_has_its_own_daemon`).
  - Fault of qrun, detached: a soft limit of the caller (`ulimit -S -t`) stayed. It is raised to the hard
    one now, except for open files, stack and core files.
  - Fault of a test: `a_daemon_whose_directory_was_moved_does_not_end_under_its_job` left a daemon behind on
    Linux.
  - Decision: `docs/decisions/2026-12-24-systemd-unit-leaves-processes-alone.md`.
- 2026-12-24 (implementer): evidence.
  - `scripts/q run -g heavy -- cargo test` on the Mac: 115 integration tests and the rest pass. The same in
    `qrun-linux`: 109 pass with a user manager, 109 without. `cargo build`, `cargo clippy --all-targets --
    -D warnings && cargo fmt --check`: clean on both systems. No daemon and no folder was left.
  - The crash tests and the new ones five times more in each case: all 10 rounds
    pass (`cargo test --test integration -- crash panic somebody_else left_ linux:: gives_its_reason`).
  - Container (`docker run -d ubuntu:24.04 sleep infinity`, no systemd, as root and as a normal user):
    `docker exec ... qrun submit -- sh -c 'sleep 5; echo job-done; exit 7'` printed `0` and ended; a second
    `docker exec ... qrun wait 0` printed `job-done` and `task 0 failed (exit 7), waited 0.3s, ran 5.1s`.
    After `kill -9` of the daemon there, the next job found nothing of the last one, which was reported as
    killed (exit 137).
  - `scripts/overlap-demo.sh ~/target/release/qrun` in `qrun-linux`, exit 0:

    ```
    One run keeps all 10 cores busy. Alone it takes 3.1s.
    run       start         end           duration
    direct 1  17:52:08.569  17:52:15.210  6.6s
    direct 2  17:52:08.569  17:52:15.205  6.6s
    qrun 1    17:52:18.859  17:52:22.147  3.2s
    qrun 2    17:52:15.544  17:52:18.787  3.2s
    direct: the two runs overlapped
    qrun: the two runs did not overlap
    ```
  - Filed: `2026-12-24-linux-second-daemon-beside-a-lost-one.md`.
  - The one open point: the run of the CI on `main` after the merge. Its box stays empty until then.
- 2026-12-24: review: approve with changes; the changes are follow-ups, added to
  `2026-12-24-linux-daemon-outlives-its-caller.md`.
- 2026-12-24: correction to "without one (`XDG_RUNTIME_DIR` pointed to nothing)" above: in the reviewer's
  shell systemd still answered through `DBUS_SESSION_BUS_ADDRESS` with only that. Both have to be unset. The
  reviewer ran the suite with both unset: 111 integration tests passed.
- 2026-12-24: merged by the merger; after the rebase onto `main`, `cargo build`, `cargo clippy --all-targets
  -- -D warnings`, `cargo fmt --check`, `cargo run -- status` and `scripts/q run -g heavy -- cargo test`
  (120 and 4 passed): all exit 0, on the Mac. The box for the CI run on `main` stays empty until that run
  has been looked at.
- 2026-12-24 (orchestrator): the CI run on `main` at 203839f is green on all four jobs, macOS included. The runs of the commits before it lack only macOS: GitHub cancelled those jobs because no Mac was free.
