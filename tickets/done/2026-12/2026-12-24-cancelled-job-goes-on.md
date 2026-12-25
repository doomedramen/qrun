---
title: End all of a cancelled job, also what `timeout` or cargo-nextest started
status: done
milestone: 2. Hardened
priority: P1
area: daemon
created: 2026-12-24
raised-by: agent
owner: loop-implementer
branch: 2026-12-24-cancelled-job-goes-on
rejections: 1
---

## Problem

`cancel` kills the process group of a job. `timeout` below a shell, and `cargo nextest` for each test, put what
they start into a process group of its own. After `cancel` has printed `cancelled task ID`, that part goes on, and
the next job of the group runs beside it. The same happens when the daemon is killed or stopped and the job is
reported as killed. `docs/goals.md` lists this under "Must never happen" (overlap past the limit).

Steps to see it, with a `QRUN_HOME` of your own:

```
qrun submit -- sh -c 'timeout 20 sh -c "while :; do date; sleep 1; done" >> /tmp/times; true'
qrun submit -- sh -c 'for i in 1 2 3; do echo next; sleep 1; done >> /tmp/times'
sleep 2; qrun cancel 0; qrun wait 1; cat /tmp/times
```

The dates go on between the lines `next`. Evidence, also for nextest and for a daemon that died:
`docs/research/2026-12-24-cancelled-job-goes-on.md`.

## Acceptance criteria

- [x] It is decided, by the procedure in `docs/decisions/README.md`, which processes belong to a job that is
      cancelled or killed, and what happens to one that the job detached on purpose (`setsid`, `set -m`).
- [x] After `cancel` of a running job, nothing that `timeout` or a tool like nextest started for it is alive when
      the next job of the group starts.
- [x] The same after the daemon was ended with SIGKILL and with SIGTERM. If that cannot be promised for one
      of them, `docs/features/daemon.md` says so.
- [x] No process is signalled that is not known to come from this job: not another job that runs beside it, not
      a job that it queued with qrun, not a daemon that a qrun inside it started.
- [x] `docs/features/cancel.md` and `docs/features/daemon.md` ("What a job leaves running", "After a crash") say what
      is ended.
- [x] Each behaviour has a test that fails on the commit before the change. The tests need neither `timeout` nor
      nextest: `set -m` in a script for `sh`, with a `wait`, gives a process a group of its own.

## Notes

- A way that worked by hand is in the finding: stop the job's group, collect the descendants of its first process,
  kill them, then cancel.
- `docs/decisions/2026-12-24-end-jobs-of-a-dead-daemon.md` ("A job that leaves its process group is not ended") and
  `docs/decisions/2026-12-24-how-a-finished-job-is-cleaned-up.md` go by the process group. The human chose that what a
  job leaves is ended "unless it detached itself".
- `2026-12-24-end-what-a-finished-job-leaves.md` changes the same code (`src/jobs.rs`). Do not work on both at once.

## Question

Rejected in three reviews, so the loop stops here. Should this ticket get one more round?

What the first two reviews found holds now: forking jobs end with `cancel`, SIGTERM and
SIGKILL, a process of root that is left after a crash is named and waited for, and what a
job has detached goes on.

Left, on macOS only: the last pass of `kill` in `src/tree.rs`
(`for m in rest.iter().rev() { end(m) }`) also takes group leaders that have ended, and
sends SIGKILL to their whole group without asking whether it is in the job's session. So a
detached session whose leader has ended without being collected is killed, if the job also
has a process that refuses signals (`sudo`), and, by reading, if the time limit is up. Rare,
but `main` leaves such a process alone.

1. **One more round** (recommended): `.filter(|m| lives(&m.process))` in that loop, a test
   for it, and the comment on group signals in `src/jobs.rs` corrected; then a fourth
   review. The reviewer's tests pass with that line.
2. **Set it aside**: the branch stays, and `cancel` keeps the gap that this ticket
   describes. `end-what-a-finished-job-leaves` then needs its own way to find what belongs
   to a job.

**Answer** (the human, 2026-12-25): option 1, one more round.

## Log

- 2026-12-24: filed from the research turn on races and identity.
- 2026-12-24 (orchestrator): area `daemon` instead of `queue`: it changes `src/jobs.rs`, as the other tickets of that area do.
- 2026-12-24 (implementer): done on the branch.
  - Decision: `docs/decisions/2026-12-24-which-processes-belong-to-a-job.md`. A job is its process group, what that has
    started, and every group that one of these leads, all in the session of the job. `setsid` detaches always;
    `set -m; CMD &` only once the shell that ran it has ended. The next ticket can use the same `tree::end_rest`.
  - New `src/tree.rs` finds and ends them: SIGSTOP to all, then SIGKILL to all but the first process, which goes
    last. `cancel` does it before it asks the daemon for the kill, a daemon that stops when pueue logs that it
    kills all, the next daemon after a crash in `end` (`src/jobs.rs`).
  - Changed test: `cancel_and_waiters_may_collect_a_running_task_together` let the job end when `cancel` asks for
    the kill. The job is stopped by then, so the test failed. It lets it end after the first look now, which is where the
    gap is. It expects the same line and exit code as before.
  - Not provoked in a test: a process of another user that cannot be ended, and SIGKILL to `cancel` itself.
    `a_job_that_was_left_stopped_can_be_cancelled` shows the state that the latter leaves. It and
    `a_job_can_cancel_itself_from_a_process_group_of_its_own` also pass without the change: they guard it.
  - Not tried: a real older `qrun` as the command or as the daemon. A safety check refused the script for that
    (it held an `rm`), and it was not tried in another form. By the code: `cancel` reads the records of the
    jobs, whose form this branch does not change, and sends the same requests as before.
- 2026-12-24 (implementer): evidence.
  - Before the change (the sources of `main` with the new tests), macOS, `scripts/q run -g heavy -- cargo test --test
    integration -- of_its_own not_part left_stopped`: `a_job_is_ended_with_what_has_a_process_group_of_its_own` and
    `what_is_not_part_of_a_job_is_not_ended_with_it` fail, each for `cancel`, SIGTERM and SIGKILL (processes of the job are left).
  - After it, rebased onto `main` at 9e5d76c, on the Mac: `scripts/q run -g heavy -- cargo test` exit 0, 152 integration tests
    pass (task 301). `cargo build`, `cargo clippy --all-targets -- -D warnings && cargo fmt --check`: clean.
  - `qrun-linux`: the new tests and those on crashes, 15 of 15 with a user manager and 15 of 15 without (tasks 293, 298),
    before the rebase, which changed nothing in how processes are found and ended. After the rebase: clippy clean and
    `cargo test --lib` 78 of 78. The whole integration suite was not run there.
- 2026-12-25 (implementer, second round): the reviewer's reasons, one by one.
  1. Criteria 2 and 3, a job whose processes start the next one and end. Fixed in `stop` (`src/tree.rs`): a process
     that was found and is gone at the next look counts as new, and a group that a process of the job leads gets SIGSTOP
     and SIGKILL as a whole, right after its leader was confirmed. Not the job's own group, nor that of the `cancel`.
     Tests: `a_chain_of_processes_is_ended_though_each_one_found_is_gone` slows the look down, so that it meets the gap
     every time; `a_job_whose_processes_start_the_next_one_and_end_is_ended` does it with `cancel`, SIGTERM and SIGKILL, but
     on a quiet machine it can also pass without the fix.
  2. After a crash, a process in another group that cannot be ended. Fixed in `kill` (`src/tree.rs`): what it was found
     through is not killed but stays stopped, so every later command finds it, says the line, and starts nothing. Remembering
     it only inside `end` would not have been enough: the next command starts a new daemon that knows nothing of it. The
     docs keep their promise. Test: `a_process_that_cannot_be_ended_is_named_in_every_try`.
  3. (a) A parent in `vfork` is not waited for any more, and a daemon that stops gives each job a share of its 3 s.
     Test: `a_parent_in_vfork_does_not_hold_up_the_end`. (b) A process whose first thread has ended counts as ended only when
     all its threads are. Test: `a_process_whose_first_thread_has_ended_is_ended_too`. Both tests are for Linux only.
  - What gap is left for signals to a group is in the decision record, "Consequences".
- 2026-12-25 (implementer, second round): trials, each round with a queue of its own and a next job that looks whether the
  first one still writes.
  - Linux, a throwaway container with 250 idle processes beside the job, 10 rounds each for `cancel`, SIGTERM, SIGKILL.
    Before: the plain script went on in 7, 6, 8; the same without `sleep` in 10, 6, 8; a loop of dash 0, 0, 0, but one
    `cancel` took 3.3 s. After: 0 of 90, the longest `cancel` 0.6 s.
  - Without the idle processes, after: 0 of 150, also for the script in a `set -m` group and in the job's own group.
  - Mac, the plain script, after: 0 of 30, the longest `cancel` 0.6 s.
  - Linux container, a setuid program that becomes root, below `timeout`, below `set -m`, and two groups deep, daemon ended
    with SIGKILL: two commands in a row named the process and started nothing. Once it had ended, the next job ran, the first
    one was reported as killed, and nothing stayed stopped. With SIGTERM the next job ran beside it, as documented.
- 2026-12-25 (implementer, second round): evidence, rebased onto `main` at 9177e85.
  - Mac: `scripts/q run -g heavy -- cargo test` exit 0, 88 unit tests, 157 integration tests, 4 of `tests/q.rs` (task 343).
    `cargo build`, `cargo clippy --all-targets -- -D warnings && cargo fmt --check`: clean.
  - `qrun-linux`: `cargo test` exit 0 before the last rebase and before the last test was added, 148 integration tests
    (task 331). After it: clippy clean, `cargo test --lib` 87 of 87, and the integration tests on ending jobs and on
    crashes, 12 of 12 (task 342).
  - The new unit tests against changed code, on `qrun-linux`: with `hold` off, a parent in `vfork` counted as running, and
    only the first thread looked at, each of the three tests fails (task 337). The test with the chain fails 5 of 5 with
    neither part of the fix (task 353). It passes with only the signals to the group, or only the SIGKILL to it, so it does
    not show that a process that is gone counts as new; that part is for a chain that no group signal reaches at once.
  - The integration test with the chain passed on the first version in its one run there (task 337): it is the trials
    above that show the difference on a busy process list.
- 2026-12-25 (implementer, third round): the reviewer's reason. A process that the job detached with `setsid` was
  stopped for good when the leader of its session had ended and its parent in the job had not collected it.
  - Fixed in `src/tree.rs`: a group gets a signal only if it is in the session of the job (`leads_in`). Linux tells the
    session of a leader that has ended, macOS does not (tried with `getsid` and `sysctl`), so there the live processes of the
    group are asked. "A live process of the group has to be in the list" would have missed a group whose processes start
    the next one and end.
  - Read for "is all that is stopped ended or continued": three more cases of that kind, all fixed.
    1. The leader is collected, or the job ends, right after the SIGSTOP to its group: the others in it were not found any more.
       Now the groups that got one are remembered, and there is always another look after it, also when the time is up.
    2. `hold` (a process that cannot be ended, after a crash): what had started a leader that has ended was
       killed, the leader collected, and what was found through it was lost: the next try found nothing and let the next
       job start. Now it stays, for the next command to find; what that could not find is killed.
    3. A list of the processes that cannot be read is tried again until the time is up. If it stays unreadable, what only the
       signal to a group has reached stays stopped (decision record, "Consequences"). Not tried.
  - Read for "only to the session of the job": the session was asked of the first process in the list, which can have ended
    or detached itself just then. Now it counts only if the process still is in the job's group.
  - Tests: `the_leader_of_a_session_or_group_can_have_ended_before_the_job_is_ended` (`cancel`, SIGTERM, SIGKILL: the detached one
    goes on, the group of the job is ended), `the_session_of_a_group_is_known_also_if_its_leader_has_ended`,
    `what_is_left_of_a_stopped_group_is_found_without_its_leader`,
    `a_process_that_cannot_be_ended_is_found_by_a_leader_that_has_ended`.
- 2026-12-25 (implementer, third round): evidence.
  - `the_leader_of_a_session_or_group_can_have_ended_before_the_job_is_ended` on `qrun-linux` with the code of 91941cb: fails for
    `cancel`, SIGTERM and SIGKILL, "it does not go on". `a_process_that_cannot_be_ended_is_found_by_a_leader_that_has_ended` fails
    with that `src/tree.rs` too. With the fix: both pass, the four integration tests on ending jobs 3 of 3 (task 366).
  - The reviewer's job in a throwaway Linux container, 2 rounds each for `cancel`, SIGTERM, SIGKILL. With 91941cb: left stopped
    in 6 of 6. With the fix, 10 rounds each beside 250 idle processes: it goes on in 30 of 30.
  - `timeout 20 bash j` in the same way, with the fix: nothing goes on in 30 of 30. The longest `cancel` of both jobs 0.31 s.
  - Both jobs on the Mac, 4 rounds each with a `QRUN_HOME` of their own: 24 of 24 right, the longest `cancel` 0.30 s.
  - `qrun-linux`, rebased onto `main` at ef663eb: `cargo test` exit 0, 153 integration tests (task 371). clippy: clean there too.
  - Mac, the same state: `scripts/q run -g heavy -- cargo test` exit 0, 161 integration tests, 4 of `tests/q.rs` (task 372).
    `cargo build`, `cargo clippy --all-targets -- -D warnings && cargo fmt --check`: clean. The trials ran before the rebase,
    which did not change `src/tree.rs`.
- 2026-12-25 (orchestrator): reopened: the human chose one more round, with the one-line fix, a test and the comment. The work so far is on the branch of the same name.
- 2026-12-25 (implementer, fourth round): the three points of the answer.
  - `src/tree.rs`: the last pass of `kill` leaves out what has ended, so no group gets SIGKILL through a leader that has ended.
    What belongs to the job in such a group is in the list itself. The decision record says so now.
  - Test: `a_detached_process_goes_on_when_the_job_cannot_be_ended_as_a_whole`, with a process that refuses signals (as for
    `cancel`, and as after a crash) and with no time left, which the reviewer had only read. On the Mac, `cargo test --lib tree::`
    without the line: fails, the detached process is gone in all three cases. With it: passes, 3 of 3 runs. The
    reviewer's three tests: two fail without the line, all pass with it. On Linux the new test also passes without the
    line, because Linux tells the session of a leader that has ended.
  - `src/jobs.rs`: the comment on signals to groups names those that `tree` sends.
  - Docs against what `main` got meanwhile: the daemon of another `QRUN_HOME` is below the job only while it starts
    (decision record and a test's comment corrected). `src/lost.rs` sends no signal. Whether the queue can be saved matters to
    `cancel` only for a job that has not started. The rest holds as it is.
  - Seen on `qrun-linux` with `cargo test --lib tree::`, once: `nothing_is_ended_in_a_group_that_is_not_the_job` failed,
    `left: (None, Some(Waits))`, because the new `sleep` was still reading its program. The fault was in the test, which takes
    that state as well now.
  - With the hold that `cancel` puts on a queued job first (`2026-12-25-cancel-says-cancelled-of-a-job-that-ran`): a job that is
    held has not started, so it has no processes. One that starts before the hold is seen as running at the next look,
    and only then are its processes ended. The two do not meet, and nothing had to be changed for it.
- 2026-12-25 (implementer, fourth round): evidence, rebased onto `main` at 25c8f36, the code of c7d627b.
  - Mac: `scripts/q run -g heavy -- cargo test` exit 0, 177 integration tests, 4 of `tests/q.rs` (task 495). `cargo build`,
    `cargo clippy --all-targets -- -D warnings && cargo fmt --check`: clean.
  - `qrun-linux`: `cargo test` exit 0, 175 integration tests, 4 of `tests/q.rs` (task 496). clippy: clean there too.
- 2026-12-25 (orchestrator): fourth review: reject, for one reason. `end_rest` in `src/cmd.rs` checks its deadline of 500 ms before it uses the job it has already found. If that `Status` answer takes longer, `cancel` leaves the job's other process groups alone, prints `cancelled task ID`, and their work goes on beside the next job (criterion 2; 4 of 4 with that answer delayed by 0.7 s). Everything else held.
- 2026-12-25 (implementer, fifth round): the reviewer's one reason, and the other way out of the same loop.
  1. `end_rest` in `src/cmd.rs` takes the time before it looks for the job. A job that was found is used, however long
     the daemon takes to say that it still runs. Test: `a_slow_answer_does_not_keep_cancel_from_ending_all_of_a_job` delays one
     `Status` answer by 0.7 s, in turn the first to the fourth.
  2. The task still runs, its record was not found, and the time is up. Until now `cancel` then had the daemon kill the
     process group, and printed `cancelled task ID`. That is enough as long as the job has no record, because it writes that
     before its command runs. But it could write it between the last look and the kill, and start something in a
     group of its own, which went on. Now `cancel` has the daemon stop the job first (pueue's pause) and looks once more: a
     record that came meanwhile is found and all of the job is ended; without one it has started nothing. A `cancel` that runs in the
     job itself leaves this out, because it would stop itself; such a job has recorded itself.
     Test: `a_job_that_records_itself_late_is_ended_as_a_whole`.
  - Not promised: a record that is there but cannot be read. Then only the process group is ended. `docs/features/cancel.md` and the
    decision record say so now. By reading, not tried.
  - If `cancel` gets SIGKILL just after the pause, `status` says `paused` instead of `running`. Both documents say so.
- 2026-12-25 (implementer, fifth round): evidence, rebased onto `main` at 12b13ce, the code of 6894f03.
  - `cargo test --test integration -- a_slow_answer a_job_that_records_itself_late a_job_that_was_left_stopped
    a_job_can_cancel_itself` on the Mac. With the `src/` from before: the two new tests fail. The first one fails for the third `Status`
    (the next job does not find itself alone), the second one with the processes of the group left. With the change: 4 of 4 pass, 3 runs.
    With point 1 alone, the second test still fails.
  - The reviewer's proxy and script on the Mac, 0.7 s: the 4th request delayed, 4 of 4 right (nothing written beside the next job or
    after it); the 3rd, 5th and 6th, once each: right.
  - Mac: `scripts/q run -g heavy -- cargo test` exit 0, 179 integration tests, 4 of `tests/q.rs` (task 508). `cargo build`,
    `cargo clippy --all-targets -- -D warnings && cargo fmt --check`: clean.
  - `qrun-linux`: `cargo test` exit 0, 177 integration tests, 4 of `tests/q.rs` (task 509). clippy: clean there too.
- 2026-12-25 (merger): merged. `cancel`, a daemon that stops and the next daemon after a crash now end all of a job, also
  what has a process group of its own (`src/tree.rs`). Review at 3a24b38: approve, no follow-ups. Rebased onto `main` at
  75b0b3a without conflict. `cargo build`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check`: exit 0.
  `scripts/q run -g heavy -- cargo test`: exit 0 (task 523).
