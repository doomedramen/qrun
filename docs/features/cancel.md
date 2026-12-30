# cancel

`qrun cancel ID`

Cancels a queued or running task. Prints `qrun: cancelled task ID`, exit 0, and one more line for each
unfinished job that the task was waiting for.

## Behaviour

- A queued or stashed task is removed from the daemon, and a result file saying
  `cancelled` is saved (see below).
- A running or paused task is killed, then collected: its log and result
  file are saved as for any finished task.
  - All [processes of the job](daemon.md#the-processes-of-a-job) are ended (SIGKILL), also what `timeout` or
    cargo-nextest has put into a process group of its own. None of them is alive when the next job of the group
    starts. What the job has detached with `setsid` goes on.
  - A program that runs as another user (`sudo`) cannot be ended and goes on.
  - A container goes on, and works beside the next job, although the line says `cancelled`: the job is only Docker's client
    ([why](daemon.md#work-that-a-server-does-for-a-job)). Name it (`docker run --rm --name NAME ...`) and end it with
    `docker kill NAME`: once it runs, instead of the `cancel`, or after it.
  - Nothing of the job goes on in between, and a job that catches SIGHUP does not get one. macOS would send it, and let
    the job go on ([decision](../decisions/2026-12-25-a-job-is-ended-from-the-outside-in.md)).
  - The command does this itself, or on Linux from another container or PID namespace has the daemon do it
    ([more](daemon.md#containers-and-sandboxes-that-share-a-queue)). So elsewhere it holds with the daemon of an older qrun, but not for the `cancel` of
    an older qrun, which ends the process group only. On macOS, with the daemon of an older qrun, the next job can start
    some milliseconds before the last processes are gone that the job has left in its own process group (`(CMD &)`). They
    have got their SIGKILL by then.
  - For some milliseconds the job is stopped. If `cancel` is killed (SIGKILL) just then, the job stays stopped and
    keeps its place; another `cancel` ends it.
  - A job that has only just started may not have recorded itself yet, which it does before its command runs. If it
    takes longer than 0.5 seconds, on a busy machine, `cancel` has the daemon stop it (`status` then says `paused`), so
    that it starts nothing unseen, looks once more, and ends it.
  - If the record of the job cannot be read, only its process group is ended. What has a group of its own can go on
    then, although the line says `cancelled`.
- A task that is done but not collected is collected. It was not cancelled, so the line is
  `qrun: task ID had already ended, ok (exit 0)`, with its own result, exit 0. The same is printed for a
  task that ended with an exit code of its own just before it was killed, by itself or because something else sent it a
  signal that it catches: `had already ended, failed (exit 3)`, as `wait` says too.
- No such task, or one that was already collected: `qrun: no task ID`, exit 125. An id never
  comes to mean another task, so no other job is cancelled in its place.

## Jobs that the cancelled one waited for

A job can queue another one with `run`, or attach to one, and wait for it ([run](run.md), "Inside a job").
`cancel` ends only the job it was given. The other one goes on, or starts later if it is still queued, and
holds its place in its group. `cancel` names each of them on stdout:

```
qrun: cancelled task 20
qrun: task 21, which it waited for, is still running (qrun cancel 21 ends it): ./build.sh
```

- The state is the one in `status` (`running`, `queued`), and the command is cut to 60 characters as there.
- They are not ended, because somebody else may wait for them too: qrun cannot see each `run` or `wait`,
  such as one of an older qrun. As long as such a job is unfinished, the same command attaches to it, and gets the result
  for the files as they were when it started.
- What such a job itself waits for is named when it is cancelled in turn.
- They are named too when the cancelled job has ended but its log or result cannot be saved: on stdout,
  before the line on stderr and exit 125 (see "Details").
- If the daemon is lost for good after `qrun: cancelled task 20`, nobody can tell their state. A note on stderr
  names them, and the exit code stays 0:
  `qrun: task 21, which task 20 waited for, may go on: the daemon is not available: ...`
- A job handed over with `submit` goes on and is not named, unless the cancelled job had a `wait` for it.
- Not known, and so not named: a job in another `QRUN_HOME`, and one that was waited for by an older qrun
  or by a command without the environment of its job.
- When the daemon crashes, nothing is named. The outer job is ended ([daemon](daemon.md), "After a crash").
  So is the one it waited for if that was running. If that was still queued, it stays queued and runs, and
  `status` shows it.

([Decision](../decisions/2026-12-24-cancel-names-the-jobs-left.md).)

## A run or wait blocked on the cancelled task

- Task was running: the `run` or `wait` prints the normal report with the task's
  result (killed) and its exit code.
- Task was queued: the `run` or `wait` prints the header `qrun: no output` and the
  result line below, and exits with 130. It is not an error of qrun (not 125).

  ```
  qrun: task 12 cancelled (exit 130), waited 3m12s, ran 0s, no log
  ```

  `waited` is the time from queueing to the cancel. To make this possible, `cancel` on
  a queued task saves a result file (`result` `cancelled`, `exit` 130, `ran_s` 0, `log` null, the other
  fields as in [log](log.md)) and
  no log file, so a later `wait ID` gives the same answer.
  For a stashed task with no queue time, `waited` counts from its creation. The
  result line is red when colour is on, like any non-zero result.
  (Human, 2026-12-24, [decision](../decisions/2026-12-24-cancelled-exit-130.md).)

## Details

Decided by an agent from the docs ([decision](../decisions/2026-12-24-milestone-1-details.md)):

- `cancel` on a queued task saves the result file first and removes the task second,
  so that a waiter never finds neither. If saving fails: one line, exit 125, and the
  task stays queued. If removing fails after the save and the task is not running,
  the saved file is deleted: one line, `qrun: the daemon refused to remove task ID`, exit
  125. If the daemon goes away for good before it
  is known whether the task was removed, the file stays: exit 125
  ([decision](../decisions/2026-12-24-cancelled-result-of-lost-daemon.md)).
- `cancelled` is printed for a queued task only once the daemon has saved its queue without it. Otherwise the
  next daemon would run it. When the queue cannot be saved
  ([decision](../decisions/2026-12-25-cancel-has-the-queue-saved-first.md)):
  - `cancel` finds that out before it does anything. The task stays queued, one line, exit 125:
    `qrun: task 12 is not cancelled, it is still queued: the daemon cannot write to PATH (is the disk full?)`
  - If it can be saved then, but no longer a moment later when the task is removed, one line, exit 125:
    `qrun: task 12 is cancelled, but the daemon could not save that: REASON; if it ends before it can, the task
    is queued again and runs (qrun status --json shows it)`. The result `cancelled` is deleted, so a `run` or `wait`
    gets `task 12 is gone`, exit 125, unless it has read the result in that moment.
- If the log or the result of a task that has ended cannot be saved: one line, `qrun: task 12 has run and ended (exit 137), but its log is
  not saved: cannot write ...`, exit 125, also if `cancel` has ended it. It says where the output is
  ([daemon](daemon.md), "When the queue cannot be saved"), and `qrun wait 12` prints the result.
- An empty log that `log` left for the queued task is deleted.
- If the task starts running between `cancel` reading it and removing it, `cancel`
  kills it and collects it as a running task. It never prints "cancelled" for a task
  that is still running.
- `cancelled` for a queued task means that it has not run and will not. The daemon would also remove a job that
  has started and ended meanwhile, with its output. So `cancel` first holds the task for 10 seconds, in which it
  cannot start, and looks at it again ([decision](../decisions/2026-12-25-cancel-holds-a-queued-job-first.md)):
  - A job that has ended by then keeps its result and its log: `qrun: task 12 had already ended, ...`.
  - If the removal is refused, the task is back in the queue at once, in its place. Its time in the queue counts
    from then.
  - If `cancel` is killed or stopped just then, the task is back in its place after those 10 seconds. Until then,
    `status` calls it `stashed`, and a job behind it may start first.
  - If the task is gone and the 10 seconds are over, for example because `cancel` was stopped for that long, one
    line, exit 125: `qrun: task 12 may have run, or may run later (then qrun status --json shows it): it is gone, and its
    removal took too long to be certain`. The result `cancelled` is deleted, and a `run` or `wait` gets `task 12 is
    gone`, exit 125, unless it has read the result in that moment.
- Every `run` and `wait` blocked on the task gets the same answer, also those attached
  by dedupe. When `cancel` and a waiter both try to collect a killed task, both
  succeed: the second reads the saved result.
- `log ID` on a task that was cancelled before it ran: `qrun: no log for task ID`, exit 125.
- A task that disappears without a saved result (for example because the daemon's files
  were deleted) is not a cancel: waiters get `task ID is gone`, exit 125.

## Works when

The tests are in `tests/integration.rs`, or in the file named before them.

"Behaviour": `a_cancelled_queued_task_is_reported_as_cancelled`, `a_stashed_task_can_be_cancelled`,
`a_paused_task_can_be_cancelled`,
`cancel_and_waiters_may_collect_a_running_task_together`, `cancel_says_that_a_job_had_already_ended`,
`every_command_starts_the_daemon` (no such task), `wait_log_and_cancel_leave_a_later_job_alone`.

"Behaviour", the processes of the job: `a_job_that_ignores_sigterm_is_ended_before_the_next_one_starts`,
`a_job_is_ended_with_what_has_a_process_group_of_its_own`,
`a_job_whose_processes_start_the_next_one_and_end_is_ended`,
`the_leader_of_a_session_or_group_can_have_ended_before_the_job_is_ended`,
`what_is_not_part_of_a_job_is_not_ended_with_it`, `a_job_can_cancel_itself_from_a_process_group_of_its_own`,
`a_job_that_was_left_stopped_can_be_cancelled`, `a_slow_answer_does_not_keep_cancel_from_ending_all_of_a_job`,
`a_job_that_records_itself_late_is_ended_as_a_whole`,
`if_the_record_of_a_job_cannot_be_read_only_its_process_group_is_ended`,
`a_job_does_not_go_on_while_it_is_ended`, `what_has_left_the_group_of_a_job_is_ended_before_the_rest`,
`a_job_that_the_system_ends_while_it_is_cancelled_is_cancelled`,
`a_job_that_ends_with_its_own_code_while_it_is_cancelled_keeps_it` (macOS). In `src/tree.rs`:
`a_job_that_goes_on_while_it_is_stopped_is_stopped_again`. Not tested: a program that runs as another
user, because the tests have no other user, and a daemon or a `cancel` of an older qrun, which the tests do not have.
Nor a container, because the tests need no Docker ([by hand](../research/2026-12-27-where-two-jobs-still-overlap.md), part 1).

"Jobs that the cancelled one waited for": `cancel_names_a_running_job_that_the_cancelled_one_waited_for`,
`cancel_names_a_queued_job_that_the_cancelled_one_waited_for`,
`cancel_does_not_name_a_job_that_the_cancelled_one_did_not_wait_for`,
`a_cancel_that_cannot_save_the_log_names_the_jobs_left`,
`a_cancel_that_loses_the_daemon_at_its_end_has_still_cancelled`,
`a_crash_ends_a_job_but_not_the_queued_one_that_it_waited_for`. What is not known is not tested.

"A run or wait blocked on the cancelled task": `cancel_and_waiters_may_collect_a_running_task_together`,
`a_cancelled_queued_task_is_reported_as_cancelled`, `a_stashed_task_can_be_cancelled`. The colour is that of every
result: `the_result_line_has_a_colour_on_a_terminal`.

"Details": `a_cancel_that_cannot_be_saved_leaves_the_task_queued`,
`a_cancel_that_the_daemon_refuses_leaves_no_result`,
`a_cancel_that_loses_the_daemon_before_the_removal_keeps_the_result`,
`a_cancel_that_loses_the_daemon_after_the_removal_does_not_say_that_the_job_goes_on`,
`a_cancel_that_the_queue_cannot_save_leaves_the_task_queued`,
`a_cancel_that_was_not_saved_says_that_the_job_may_run`,
`a_cancel_that_cannot_save_the_log_names_the_jobs_left`,
`a_task_that_starts_while_it_is_cancelled_is_killed`, `a_job_that_is_about_to_be_removed_does_not_start`,
`a_cancel_leaves_a_job_that_has_run_its_result`, `a_removal_that_comes_too_late_is_not_called_a_cancel`,
`a_cancel_that_dies_leaves_the_job_in_its_place`, `cancel_and_waiters_may_collect_a_running_task_together`,
`a_cancelled_queued_task_is_reported_as_cancelled` (no log),
`a_task_that_disappears_is_not_reported_as_cancelled`.
