---
title: End what a finished job leaves running, before the next job starts
status: in-progress
milestone: 2. Hardened
priority: P1
area: daemon
created: 2026-12-24
raised-by: human
owner: loop-implementer
branch: 2026-12-24-end-what-a-finished-job-leaves
rejections: 0
blocked-by: 2026-12-24-suite-passes-on-linux.md, 2026-12-24-cancelled-job-goes-on.md
---

## Problem

A job is over when its first process ends. A server or a watcher that it left behind runs on beside the
next job and makes the result of a benchmark wrong, which is what qrun exists to prevent. The human chose
that it is ended with the job (`docs/decisions/2026-12-24-review-pack-recommendations.md`, 3).

Steps to see it: `qrun run -- sh -c 'sleep 60 & echo done'`, then `ps -o pid,pgid,command`: the `sleep`
is still there.

## Acceptance criteria

The behaviour is decided: `docs/features/daemon.md`, "What a job leaves running", and the point on it in
"After a crash".

- [ ] After a job whose first process has ended, with exit 0, with another code or by a signal, no process
      of its process group is left, also when no other job waits.
- [ ] The next job in the same place does not start before they are gone. The test provokes the gap
      directly: the second job looks for the process that the first one left, for several rounds.
- [ ] With a limit of 2, the job that runs beside the finished one is not touched.
- [ ] The job's exit code, output and result line are those of its first process, and `run` still returns
      within 1 second of its end.
- [ ] A process that has left the process group lives on and does not hold up the next job, also not after
      a crash of the daemon.
- [ ] What cannot be ended within 3 seconds holds up neither the next job nor a later daemon, and the
      daemon's log names it. The decision is unit-tested; no test needs another user.
- [ ] If the daemon dies after the job has ended and before what it left is gone, the next daemon ends it.
- [ ] A process group is signalled only by the rules that hold after a crash (`whose` and `kill_group` in
      `src/jobs.rs`): never one whose number now belongs to something else.
- [ ] `what_a_finished_job_left_behind_does_not_hold_up_the_next_daemon` shows today's behaviour, a process
      in the job's group that lives on. It is changed to the new one, and the log says how.
- [ ] The README says that what a job leaves running is ended, and how a job detaches something on purpose
      on macOS and Linux. Both ways are shown to work, each on its system.
- [ ] `docs/architecture.md` (the row on `src/jobs.rs`) matches.
- [ ] Each behaviour has a test that fails on the commit before the change, and all pass on macOS and on
      Linux, with and without a systemd user manager.

## Notes

- `2026-12-24-cancelled-job-goes-on.md` asks which processes belong to a job that is cancelled or killed, and
  changes the same code. Do not work on both at once.
- `docs/decisions/2026-12-24-how-a-finished-job-is-cleaned-up.md`, and
  `docs/decisions/2026-12-24-end-jobs-of-a-dead-daemon.md` for the records of process groups.
- pueue notes the end of a job and starts the next one in the same step
  (`daemon/process_handler/finish.rs` in the crate `pueue`), and its callback runs beside that, so neither
  gives the promise about the next job. One way, not tried: a thread of the daemon sees that the
  first process of a record has ended, ends the group and then removes the record; the shell lines
  that start a job (`shell_command`) wait until no older record has the same place in the same group.
- Those lines must stay invisible to the job (`a_job_does_not_notice_that_it_is_recorded`), and must not
  depend on the job's `PATH` (`2026-12-24-job-that-never-started.md`).
- `unfinished` in `src/jobs.rs` picks only the records of running jobs after a crash. A record that is
  still there for a job that had ended now means that its rest has to be ended too.
- It waits for `2026-12-24-suite-passes-on-linux.md`, because the same code has never worked on Linux.
  How to run something there: `.loop/local.md`.

## Log

- 2026-12-24: filed from the human's answers to the review pack of milestone 1. On macOS, `set -m` in a
  script for `/bin/sh` was seen to give a background process a group of its own; `nohup` and `&` did not.
  `setsid` on Linux was not run.
