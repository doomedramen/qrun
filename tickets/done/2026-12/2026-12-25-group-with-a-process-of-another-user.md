---
title: On macOS, end the rest of a finished job also if a process of another user is among it
status: done
milestone: 2. Hardened
priority: P2
area: daemon
created: 2026-12-25
raised-by: agent
owner: loop-implementer
branch: 2026-12-25-group-with-a-process-of-another-user
rejections: 0
---

## Problem

What a finished job leaves running is ended with it (`docs/features/daemon.md`, "What a job leaves running"). On macOS, if
one process of its group runs as another user, such as `sudo CMD &`, nothing of the group is ended: also not the job's
other processes, which run on beside the next job. The daemon stands still for 3 seconds, too.

The reason: `platform::process` in `src/jobs.rs` cannot read the start of a process of another user, so `whose` says
`Unknown`, and then no signal is sent. That is the rule for a job after a crash, and it is there on purpose
(`docs/decisions/2026-12-24-setuid-programs-and-the-kept-queue-file.md`). On Linux the start can be read, and only the
other user's process stays (seen in a container with a program that is setuid root).

`tree::look` does read the start of such a process, by `sysctl`. It is not clear that this is enough to confirm it.

## Acceptance criteria

- [x] A decision says whether a process of another user can be confirmed as the job's on macOS, and by what.
- [x] If it can: the job's own processes in such a group are ended, when the job finishes and after a crash, and what
      cannot be ended is named as before. A unit test shows it without another user.
- [x] (does not apply: it can) If it cannot, the reason is in the decision, and `docs/features/daemon.md` stays as it is.
- [x] The 3 seconds are a limit for all jobs that end together, as in `end_finished`, or `docs/features/daemon.md` says
      that they count per job.
- [x] `end_rest` in `src/tree.rs` leaves nothing of the job's own group stopped when something else ends the first process
      while what is outside the group is being ended: what was already found of the group is ended all the same. A test.
- [x] The comment on `signal_group` in `src/tree.rs` no longer says that the job's first process always ends last.
- [x] After a crash one job whose process hangs while it ends does not use up the time of the others (`Left::settle` in
      `src/jobs.rs`): each gets a share, as in `end_finished`. A test. "Holds nothing up" in `docs/features/daemon.md` and
      "also after a crash" in `docs/decisions/2026-12-26-a-process-that-is-ending-is-waited-for.md` are then true.
- [x] `platform::group` does not take a group for empty because a process forked and ended between the list of numbers and the
      look at each: if a listed process is gone, it lists again, within the time limit. A test, or the reason why there is none.

## Notes

- `docs/decisions/2026-12-25-a-finished-job-is-cleaned-up-as-pueue-notes-its-end.md`.

## Log

- 2026-12-25: filed from `2026-12-24-end-what-a-finished-job-leaves.md`.
- 2026-12-25 (merger): criterion added from the review of `2026-12-24-end-what-a-finished-job-leaves`: three jobs with a leftover
  that could not be ended blocked the daemon for about 9 s (`status` took 8.5 s, the three `run` calls returned after 10.6 s).
  The 3 s also count in the job's "ran" time.
- 2026-12-25 (orchestrator): took in two follow-ups from the review of `2026-12-25-macos-ends-a-stopped-job-early`. The first
  is very rare: the second look with `is_job` finds the job gone, `end_rest` returns `Ok(None)`, and the rest stays stopped
  (shown with a unit probe). By reading, the daemon of this version cleans up through `end_left`; an older one does not.
- 2026-12-26 (orchestrator): the last two criteria come from the review of
  `2026-12-25-two-tests-fail-now-and-then-on-macos`. The first was shown at the level of `end()` (5 of 5 rounds: no job starts,
  exit 2, a second try works). The second is by reading only, never seen.
- 2026-12-26 (implementer): done, on top of `2026-12-25-two-tests-fail-now-and-then-on-macos`.
  - It can be confirmed, by family and start: `docs/decisions/2026-12-26-a-process-of-another-user-can-be-the-jobs-on-macos.md`.
    Seen with a small C program: for 199 of 199 processes of other users `proc_pidinfo` told the family and refused the
    start, and `sysctl` told the start. `/usr/bin/top` keeps family and start when a shell becomes it. Read in the kernel's
    published `proc_info.c`: the question for the family does not check the user, that for the start does. Not tried: a real
    `sudo` on the Mac.
  - `platform::process` takes the start from `sysctl`, whether or not qrun may signal the process. Tests:
    `a_process_of_another_user_is_known_by_its_family_and_start` (launchd, no signal),
    `the_job_of_a_process_that_cannot_be_ended_is_ended` (a finished job, and one after a crash).
  - The 3 seconds are shared by the jobs that end together (`end_left`): pueue reads all exit codes before it tells of
    the first. Test: `jobs_that_end_together_share_the_time`. Tried in a throwaway Ubuntu container, three groups, each job
    leaves a `sleep` and a program that has become root: `status` was held up for 9.3 s and the `run` calls returned after
    9.6 s with `main`; with this branch the `run` calls returned after 3.7 s. Each time the three `sleep` were gone, the three of root
    were left, and the log named the three groups.
  - `Left::settle` gives each job its share. Test: `a_job_that_hangs_leaves_the_others_their_time`.
  - `tree::end_rest` keeps what it has stopped of the job's own group for the next round. Test:
    `what_was_stopped_is_ended_also_if_the_first_process_ends_meanwhile`.
  - Without the fix both of these tests failed in 3 of 3 rounds (`cargo test --lib -- what_was_stopped a_job_that_hangs`).
  - `group` lists again if a listed process has ended (`list_again`). Test:
    `a_group_is_empty_only_if_a_second_list_shows_nothing_new`. The test gives it the lists: the moment itself cannot be provoked.
  - Checks. macOS: `scripts/q run -g heavy -- cargo test`: exit 0 (task 670, ran 1m15s; 219 passed in the integration tests). Linux
    (`qrun-linux`): `cargo test` through the queue, exit 0 (task 671). Both ran before the rebase onto `main` (67d5a3f), which
    changed nothing in `src`, `tests` or `docs`. After it: `cargo build`, `cargo clippy --all-targets -- -D warnings`,
    `cargo fmt --check` and `cargo test --test docs` pass. A few unit tests were also run by themselves, outside the queue.
- 2026-12-26 (merger): merged. On macOS a process of another user is confirmed by its family and start, so the job's own
  processes in such a group are ended; jobs that end together share the 3 seconds; smaller fixes in `end_rest`,
  `Left::settle` and `platform::group`. Reviewer verdict on 696cb97: approve with changes; follow-ups are in
  `tickets/open/2026-12-26-each-job-gets-its-share-of-the-time.md`. After a rebase onto a7f5a55: `cargo build`,
  `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check`, `cargo test --no-run` exit 0;
  `scripts/q run -g heavy -- cargo test` exit 0 (task 683, ran 1m15s).
