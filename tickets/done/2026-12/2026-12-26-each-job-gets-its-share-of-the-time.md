---
title: Give each job its share of the time when several must be ended, also after one that cannot be
status: done
milestone: 2. Hardened
priority: P2
area: daemon
created: 2026-12-26
raised-by: agent
owner: loop-implementer
branch: 2026-12-26-each-job-gets-its-share-of-the-time
rejections: 0
blocked-by: 2026-12-25-group-with-a-process-of-another-user.md
---

## Problem

Since `2026-12-25-group-with-a-process-of-another-user` the jobs that must be ended together share one limit of 3 seconds
(`src/jobs.rs`). Three things do not fit `docs/features/daemon.md` ("each gets its share") and point 4 of
`docs/decisions/2026-12-26-a-process-of-another-user-can-be-the-jobs-on-macos.md`. The first two were seen with unit probes.

1. After a crash, `Left::settle` returns at the first job that cannot be ended. The jobs after it get no share, and live on in
   every further try. No new job starts meanwhile (exit 2), so nothing overlaps. By reading: a job that needs longer than its
   share to die now gives exit 2 although time is left.
2. On macOS `end` returns `Ok` for a process that is still ending when its share is over, and `end_all_left` does not try it
   again. It counted as gone after 1.5 s with 2 jobs and after 0.6 s with 5, where the doc says 3 s. The next job could then
   meet its port or its lock. Unlikely: such endings were measured at up to 36 ms.
3. If the queue cannot be saved, the 3 seconds count again for each job. Only the decision record says so.

## Acceptance criteria

- [x] `Left::settle` goes through all jobs before it reports the one that stands in the way, and uses the time that is left for
      those that were late.
- [x] A process that is still ending when its share is over is tried again in the time that is left, when jobs finish and after
      a crash.
- [x] The daemon is held up no longer than `docs/features/daemon.md` says; the doc names the exception of 3.
- [x] A test for each of 1 and 2 that failed before, and does not depend on load.
- [x] As before: no signal to a process that is not confirmed as the job's.

## Log

- 2026-12-26 (orchestrator): filed from the review of `2026-12-25-group-with-a-process-of-another-user`.
- 2026-12-26 (implementer): done.
  - `end_all` in `src/jobs.rs` is now the one way in which several jobs are ended, when jobs finish and after a crash: each
    gets its share, then those that were late share what is left, until none is late or the time is up. `settle` reports only
    after that. A process that is still ending when its share is over counts as late. `end` keeps what it has found in a `Job`,
    so that a later try does not forget that the first process was killed, or a process outside the group that stays.
  - Who gets a signal is decided as before: `whose`, `kill_group` and `tree` are unchanged, and each try confirms anew.
  - Decided: `docs/decisions/2026-12-26-late-jobs-get-the-time-that-is-left.md`. It overturns "no second try after a crash"
    (point 4 of `2026-12-26-a-process-of-another-user-can-be-the-jobs-on-macos.md`). `docs/features/daemon.md` names the
    exception of 3, and that what finished jobs have left can take 3 seconds more after a crash.
  - Failed before: with the tests put into the old code, `cargo test --lib -- their_time all_of_the_time`: 0 passed, 3 failed.
    `a_job_that_cannot_be_ended_leaves_the_others_their_time` (the second job lived on),
    `a_job_that_hangs_leaves_the_others_their_time` (gave up after 3.1 s of 6), `what_hangs_while_it_ends_is_waited_for_in_all_of_the_time`
    (after 1.6 s of 3). They compare only with the least time that it must take, so load does not make them fail.
    `a_job_that_was_late_is_tried_again` and `jobs_that_end_together_share_the_time` wait for no time at all.
  - macOS: `scripts/q run -g heavy -- cargo test` (task 695): exit 0. Linux (`qrun-linux`):
    `scripts/q run -g heavy -- orb -m qrun-linux bash -lc 'cd ~/shr && cargo test'` (task 696): exit 0.
    `cargo build`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check`: exit 0.
  - By hand on Linux, with a `QRUN_HOME` of its own and without systemd: `sh -c 'sudo -n sleep 301; true'` in one group and
    `sh -c 'sleep 302; true'` in another, then `kill -9` of the daemon. The next `qrun status`: exit 2 after 3.05 s, it names the
    group of the first job, and only the `sleep 301` of root is left. The same again after 3.05 s. Once that was ended: exit 0, and
    both jobs are reported as killed (exit 137). No real `sudo` was tried on the Mac.
- 2026-12-26 (merger): done, merged. Jobs that were late get the time that is left, also after a crash. Reviewer approved
  `4c7f5ca`, no follow-ups. After the rebase onto `main`: `cargo build`, `cargo clippy --all-targets -- -D warnings`,
  `cargo fmt --check`, `cargo test --no-run`: exit 0. `scripts/q run -g heavy -- cargo test` (task 711): exit 0.
