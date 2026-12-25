---
title: End what a finished job leaves running, before the next job starts
status: done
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

- [x] After a job whose first process has ended, with exit 0, with another code or by a signal, no process
      of its process group is left, also when no other job waits.
- [x] The next job in the same place does not start before they are gone. The test provokes the gap
      directly: the second job looks for the process that the first one left, for several rounds.
- [x] With a limit of 2, the job that runs beside the finished one is not touched.
- [x] The job's exit code, output and result line are those of its first process, and `run` still returns
      within 1 second of its end.
- [x] A process that has left the process group lives on and does not hold up the next job, also not after
      a crash of the daemon.
- [x] What cannot be ended within 3 seconds holds up neither the next job nor a later daemon, and the
      daemon's log names it. The decision is unit-tested; no test needs another user.
- [x] If the daemon dies after the job has ended and before what it left is gone, the next daemon ends it.
- [x] A process group is signalled only by the rules that hold after a crash (`whose` and `kill_group` in
      `src/jobs.rs`): never one whose number now belongs to something else.
- [x] `what_a_finished_job_left_behind_does_not_hold_up_the_next_daemon` shows today's behaviour, a process
      in the job's group that lives on. It is changed to the new one, and the log says how.
- [x] The README says that what a job leaves running is ended, and how a job detaches something on purpose
      on macOS and Linux. Both ways are shown to work, each on its system.
- [x] `docs/architecture.md` (the row on `src/jobs.rs`) matches.
- [x] Each behaviour has a test that fails on the commit before the change, and all pass on macOS and on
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
- 2026-12-25 (implementer): built. Decision: `docs/decisions/2026-12-25-a-finished-job-is-cleaned-up-as-pueue-notes-its-end.md`.
  - pueue logs `Task N finished with result: ...` after it has read the exit code and before it notes the result or starts a job.
    The daemon hears that line in the same thread, and ends there what is left of every job whose first process has ended
    (`end_left` in `src/jobs.rs`, called from `src/results.rs`), with the function that ends a job after a crash. Then it removes
    the record. So no job waits for a record, and nothing had to change in the shell lines that start a job.
  - The result is noted before the first signal. If the daemon dies meanwhile, the next one ends the rest, the job keeps its
    result, and what cannot be ended holds up nothing.
  - A record stays if the queue was not saved since the job started. Otherwise the next daemon would run it again.
  - `what_a_finished_job_left_behind_does_not_hold_up_the_next_daemon`: a finished job leaves nothing in its group any more. So the
    test writes a record as an older qrun leaves it, for a process that the job has detached, and kills the daemon. The process
    used to live on; now it has to be gone before the queued job starts.
  - Changed in the documents: on Linux the way to detach is `setsid -w sh -c 'CMD &'`. With `setsid CMD &` the job can end before
    `setsid` has made the session, and `CMD` is killed.
  - Two versions at once, tried by hand in both directions: with the older daemon and the newer command `sleep` stays, as before, and is gone
    once the new daemon has taken over; with the newer daemon and the older command it is ended.
  - `2026-12-25-macos-ends-a-stopped-job-early.md`, by reading, not tested: if the first process of a cancelled job ends early, the
    daemon now ends what is left of the job's own group, and what that has started, before the next job starts. Not covered is a
    process group that the first process itself has started: with its parent gone, the daemon cannot tell it from a detached one. So the
    first criterion holds only in part, and none was marked. `cancel` would have to end what is outside the job's group first, as that
    ticket notes. That is a change in `src/tree.rs`, left out here.
- 2026-12-25 (implementer): evidence.
  - With the `src/` from before, on the Mac: `what_a_finished_job_leaves_is_ended_with_it`,
    `the_next_job_starts_once_nothing_is_left_of_the_one_before_it`, `the_job_beside_a_finished_one_is_not_touched` and
    `what_a_finished_job_left_behind_does_not_hold_up_the_next_daemon` fail; `a_job_can_leave_something_running_on_purpose` passes,
    as it did hold. With the change all pass, on the Mac and in `qrun-linux` with and without a user manager. The unit tests on
    `end_left` and `Stays` do not compile without the change.
  - With the record always removed, `the_record_of_a_finished_job_stays_until_the_queue_has_its_start` fails.
  - `qrun run -- true`, 2 x 30 times each, release builds: median 542 and 540 ms before, 541 and 541 ms after. A job that leaves a
    `sleep`: 542 and 537 ms.
  - A container (`ubuntu:24.04`, a normal user) with a job that leaves a process of root and one of its own: exit 3 after 4.1 s, its own one is
    ended, `cannot end process group 34, which a finished job has left running; the next job runs beside it` in the log. The next
    job, and one after `kill -9` of the daemon, took 0.8 s.
  - Filed: `2026-12-25-group-with-a-process-of-another-user.md`, `2026-12-25-result-lost-when-the-daemon-is-process-1.md`.
  - Mac: `scripts/q run -g heavy -- cargo test` exit 0, 104 unit tests, 187 integration tests, 4 of `tests/q.rs` (task 534).
    `cargo build`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check`: clean.
  - `qrun-linux`: `cargo test` exit 0 with a user manager and without one, 104 unit tests, 185 integration tests, 4 of
    `tests/q.rs` each (task 535). clippy: clean there too.
- 2026-12-25 (merger): merged and done. What a finished job leaves in its process group is ended before the next job starts. Review at 1c9775a:
  approve with changes, nothing blocks; its two follow-ups went into open tickets. After the rebase onto `main`: `cargo build`,
  `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check` exit 0; `scripts/q run -g heavy -- cargo test` exit 0, 104 unit,
  213 integration, 4 of `tests/q.rs`, 2 of `tests/docs.rs` (task 553).
