# log

`qrun log ID [--print]`

Prints the path of a task's full log, or with `--print` the log itself.

## Behaviour

- For a collected task: the saved log. the newest one for that id.
- For a task the daemon still holds (queued, running, or done but not collected): a
  snapshot of what it has printed so far is written to the log path, and that is used. It
  is empty for a queued task.
- The log holds the exact bytes the job printed, UTF-8 or not, and `--print` prints them,
  for a collected task after the line described in "Which task".
- No log: `qrun: no log for task ID`, exit 125. That is also the answer when the newest saved
  result of the id is a task that was cancelled before it ran ([cancel](cancel.md)).

## Saved files

For every collected task, in `~/.cache/qrun/logs/` (or `$QRUN_HOME/logs/`):

- `YYYYMMDD-HHMMSS.UUUUUUZ-ID.log`: the full output. The time is when the task was
  created, to the microsecond and in UTC (hence the `Z`), not in local time.
- The same name with `.json`: `id`, `group`, `command`, `dir`, `created_at` (in UTC),
  `result`, `exit`, `waited_s`, `ran_s`, `log`. A task that was cancelled before it ran has
  only this file, with `log` null.

So two tasks never share a file, also when they have the same id and were created in the
same second, and every process finds the same name whatever its time zone
([decision](../decisions/2026-12-24-saved-result-names-in-utc.md)). A `run` or `wait` that
has seen its task also compares `created_at` in the `.json`, and never reports the result of
another task with the same id.

## Which task

(Human, 2026-12-24.) When `wait ID` or `log ID` answers from a saved
result, and not from a task this process has just watched finish, the output shows
which task it was, so that a reused id is not mistaken for another task.

One extra line before the report, only in that case:

```
qrun: saved result of task 12, created 2026-12-18 21:15:00: cargo test --release
```

The time is the task's creation time in local time; the command is cut to 60
characters. For `wait` and `log --print` the line goes to stdout, first. For `log`
without `--print` it goes to stderr, so that stdout stays the bare path.
A `run`, or a `wait` that blocked until the task finished, does not print it, also
when it ended up reading the saved file (another process collected the task first, or
it was cancelled).

Details ([decision](../decisions/2026-12-24-milestone-1-details.md)): the command is cut as `status` cuts it; a command with newlines is
shown on one line, each newline as a space. "Newest" means the latest creation time.
If the `.json` beside a `.log` is missing or unreadable, `log` gives the path without
the line and `wait` answers `task ID is gone`, exit 125.

## Pruning

Both are deleted once they are 7 days old. Pruning runs each time a task is
collected.

## Works when

`tests/integration.rs`: `wait_and_log_say_which_task_a_saved_result_belongs_to`,
`tasks_with_the_same_id_do_not_share_saved_files`,
`a_waiter_does_not_report_the_result_of_another_task`,
`saved_results_do_not_depend_on_the_time_zone`, `output_is_saved_byte_for_byte`,
`log_of_a_queued_job_is_empty`.
