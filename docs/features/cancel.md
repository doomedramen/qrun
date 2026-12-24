# cancel

`qrun cancel ID`

Cancels a queued or running task. Prints `qrun: cancelled task ID`, exit 0.

## Behaviour

- A queued or stashed task is removed from the daemon, and a result file saying
  `cancelled` is saved (see below).
- A running or paused task is killed, then collected: its log and result
  file are saved as for any finished task.
- A task that is done but not collected is collected. It was not cancelled, so the line is
  `qrun: task ID had already ended, ok (exit 0)`, with its own result, exit 0.
- No such task, or one that was already collected: `qrun: no task ID`, exit 125. An id never
  comes to mean another task, so no other job is cancelled in its place.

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
`a_cancel_that_the_daemon_refuses_leaves_no_result`,
`a_task_that_starts_while_it_is_cancelled_is_killed`,
`cancel_and_waiters_may_collect_a_running_task_together`.
