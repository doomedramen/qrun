# cancel

`qrun cancel ID`

Cancels a queued or running task. Prints `qrun: cancelled task ID`, exit 0, and one more line for each
unfinished job that the task was waiting for.

## Behaviour

- A queued or stashed task is removed from the daemon, and a result file saying
  `cancelled` is saved (see below).
- A running or paused task is killed, then collected: its log and result
  file are saved as for any finished task.
- A task that is done but not collected is collected. It was not cancelled, so the line is
  `qrun: task ID had already ended, ok (exit 0)`, with its own result, exit 0. The same is printed for a
  task that ended by itself just before it was killed.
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
- They are not ended, because somebody else may wait for them too: qrun cannot see a `run` or `wait`
  outside a job. As long as such a job is unfinished, the same command attaches to it, and gets the result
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
  result line below, and exits with 130. It is not an qrun error (not 125).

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
  is known whether the task was removed, the file stays: exit 2
  ([decision](../decisions/2026-12-24-cancelled-result-of-lost-daemon.md)).
- `cancelled` is printed for a queued task only once the daemon has saved its queue without it. Otherwise the
  next daemon would run it. When the queue cannot be saved
  ([decision](../decisions/2026-12-25-cancel-has-the-queue-saved-first.md)):
  - `cancel` finds that out before it does anything. The task stays queued, one line, exit 125:
    `qrun: task 12 is not cancelled, it is still queued: Failed to save state...`
  - If it can be saved then, but no longer a moment later when the task is removed, one line, exit 125:
    `qrun: task 12 is cancelled, but the daemon could not save that: REASON; if it ends before it can, the task
    is queued again and runs (qrun status shows it)`. The result `cancelled` is deleted, so a `run` or `wait`
    gets `task 12 is gone`, exit 125, unless it has read the result in that moment.
- If the log or the result of a task that has ended cannot be saved: one line, `qrun: task 12 has ended, but
  cannot be collected: cannot write ...`, exit 125. `qrun wait 12` prints the result once there is room.
- An empty log that `log` left for the queued task is deleted.
- If the task starts running between `cancel` reading it and removing it, `cancel`
  kills it and collects it as a running task. It never prints "cancelled" for a task
  that is still running.
- Every `run` and `wait` blocked on the task gets the same answer, also those attached
  by dedupe. When `cancel` and a waiter both try to collect a killed task, both
  succeed: the second reads the saved result.
- `log ID` on a task that was cancelled before it ran: `qrun: no log for task ID`, exit 125.
- A task that disappears without a saved result (for example because the daemon's files
  were deleted) is not a cancel: waiters get `task ID is gone`, exit 125.

## Works when

`tests/integration.rs`: `a_cancelled_queued_task_is_reported_as_cancelled`,
`a_stashed_task_can_be_cancelled`,
`a_task_that_disappears_is_not_reported_as_cancelled`,
`wait_log_and_cancel_leave_a_later_job_alone`,
`a_cancel_that_cannot_be_saved_leaves_the_task_queued`,
`a_cancel_that_the_queue_cannot_save_leaves_the_task_queued`,
`a_cancel_that_was_not_saved_says_that_the_job_may_run`,
`a_cancel_that_the_daemon_refuses_leaves_no_result`,
`a_task_that_starts_while_it_is_cancelled_is_killed`,
`cancel_and_waiters_may_collect_a_running_task_together`,
`cancel_says_that_a_job_had_already_ended`.

"Jobs that the cancelled one waited for": `cancel_names_a_running_job_that_the_cancelled_one_waited_for`,
`cancel_names_a_queued_job_that_the_cancelled_one_waited_for`,
`cancel_does_not_name_a_job_that_the_cancelled_one_did_not_wait_for`,
`a_cancel_that_cannot_save_the_log_names_the_jobs_left`,
`a_cancel_that_loses_the_daemon_at_its_end_has_still_cancelled`,
`a_crash_ends_a_job_but_not_the_queued_one_that_it_waited_for`. What is not known is not tested.
