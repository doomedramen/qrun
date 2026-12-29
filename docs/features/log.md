# log

`qrun log ID [--print]`

Prints the path of a task's full log, or with `--print` the log itself.

## Behaviour

- For a collected task: the saved log. That needs no daemon ([daemon](daemon.md), "Errors").
- For a task the daemon still holds (queued, running, or done but not collected): a
  snapshot of what it has printed so far is written to the log path, and that is used. It
  is empty for a queued task. If a job has ended and its log cannot be saved, one line says where its output is, exit 125
  ([daemon](daemon.md), "When the queue cannot be saved").
- For a task that has not ended, one line on stderr says so, with and without `--print`, before anything goes
  to stdout ("A job that has not ended").
- The log holds the exact bytes the job printed, UTF-8 or not (one exception: "A job that empties its own
  log"), and `--print` prints them,
  for a collected task after the line described in "Which task". What `--print` has begun to print
  does not change when the job goes on or is collected meanwhile. The log is not held in memory.
- No log: `qrun: no log for task ID`, exit 125. That is also the answer for a task that
  was cancelled before it ran ([cancel](cancel.md)) or could not be started.

## A job that has not ended

(Human, 2026-12-26, [decision](../decisions/2026-12-26-answers-to-the-review-pack-of-milestone-2.md).) The copy
never grows, so an agent that looks at it twice would take the job for hung. So `log` prints one line on stderr:

```
qrun: task 44 is still running; this is a copy of its output so far
qrun: task 45 is still queued
```

- The word is the state that `status` shows. A `paused` job gets the first line, a `stashed` one the second.
- stdout and the exit code are the same as without the line, also when the line cannot be written. If stderr is
  a full pipe that nobody reads, the line is left out.
- A job that has ended gets no such line, whether its result has been read or not.
- `log` asks for the state after it has made the copy. If the job ended while the copy was made, `log` makes it
  once more, now with all of the output, and prints no line. A job can still be called running for up to about
  300 ms after its end, because the daemon looks for finished jobs every 300 ms ([run](run.md)), or if it ends
  between that question and the print. What is printed can then be all of its output or a part.

## A job that empties its own log

A job writes straight into its log file. On Linux, opening `/dev/stderr` or `/dev/stdout` opens that file
again from its start. So in a job there:

- `echo message > /dev/stderr`, the same with `/dev/stdout`, and `| tee /dev/stderr` empty the log. What the
  job printed before is lost, and NUL bytes can stand in its place. `run` and `wait` then leave them out and
  say so ([run](run.md), "Output"). If the job prints nothing after that, there are no NUL bytes, and nothing
  tells of the loss. The same holds if the message is as long as what was lost, or longer; of a longer one the
  next output also overwrites a part: `seq 2; echo a-much-longer-line-than-that > /dev/stderr; echo last`
  leaves `a-mulast` and `nger-line-than-that`.
- `>> /dev/stderr` loses no earlier line, but the next output can overwrite the message.
- `echo message >&2` is safe. Use that in scripts.

The exit code is right in every case. On macOS nothing is lost. Without qrun, `sh script > file 2>&1` does
the same on Linux. ([Decision](../decisions/2026-12-24-a-job-can-empty-its-own-log-on-linux.md).)

## Saved files

For every collected task, in `~/.cache/qrun/logs/` (or `$QRUN_HOME/logs/`):

- `YYYYMMDD-HHMMSS.UUUUUUZ-ID.log`: the full output. The time is when the task was
  created, to the microsecond and in UTC (hence the `Z`), not in local time.
- The same name with `.json`: `id`, `group`, `command`, `dir`, `created_at` (in UTC),
  `result`, `exit`, `reason`, `waited_s`, `ran_s`, `log`. A task that was cancelled before it ran or
  is `not started` has only this file, with `log` null. `reason` says why a task is `not started`, and is
  null for every other.

The log of a finished job is not copied, so it needs no room of its own beside the daemon's file: on macOS it is a clone, on Linux the
daemon's file is moved. The saved log does not change after that, also if something that the job has detached goes on printing. While
such a process has the file open, Linux copies, and so do both systems where this cannot be done: `logs/` on another file system, or HFS+.
The time of the file is that of the saving. If the log cannot be saved: [daemon](daemon.md), "When the queue cannot be saved".
([Decision](../decisions/2026-12-29-a-log-that-cannot-be-saved-hides-no-result.md).)

No two tasks have the same id ([architecture](../architecture.md), "Task identity"), so they
never share a file, and every process finds the same name whatever its time zone
([decision](../decisions/2026-12-24-saved-result-names-in-utc.md)). A `run` or `wait` that
has seen its task also compares `created_at` in the `.json`, and never reports a result
with another one.

These files can hold secrets: all that a job printed, and its whole command line. So qrun makes the folder `logs/` with
mode 0700, whatever the umask, as it makes the daemon's directory and the cache folder. That keeps out other users, but not root. The files
themselves have the usual mode, 0644 with umask 022. A folder that is already there, or a link to one, keeps its mode,
so you can open it to others. A version from before 2026-12-29 let the umask decide, which usually gave 0755;
`chmod 700 ~/.cache/qrun/logs` closes such a folder.

## Result words

The word in the result line of `run` and `wait`, which is also `result` in the `.json`:

| Word | Exit code | What it means |
|---|---|---|
| `ok` | 0 | The job ended with 0. |
| `failed` | the job's own | The job ended with another code. |
| `killed` | 137 | The job was ended by a signal, whichever it was, by `cancel`, or together with its daemon ([run](run.md), "Output"). |
| `cancelled` | 130 | The task was cancelled before it ran ([cancel](cancel.md)). |
| `not started` | 125 | The job's turn came, but it could not be started ([run](run.md), "Errors") or recorded ([daemon](daemon.md), "After a crash"). It did nothing. |
| `result unknown` | 125 | The job ran, but nobody knows how it ended: the daemon could neither save nor note it ([daemon](daemon.md), "When the queue cannot be saved"). |

## Which task

(Human, 2026-12-24.) When `wait ID` or `log ID` answers from a saved
result, and not from a task this process has just watched finish, the output shows
which task it was. The line dates from when ids were still reused; it stays, because the
human chose it.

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

Details ([decision](../decisions/2026-12-24-milestone-1-details.md)): the command is cut as `status` cuts it; a newline or another
control character in it is shown as a space. So it is in every line of qrun's own, such as an error that names a directory, and in
the path of the log in a report. Only the path that `log` prints is exact. Saved files of a
qrun from before ids were unique can share an id; then the latest creation time counts.
If the `.json` beside a `.log` is missing or unreadable, `log` gives the path without
the line and `wait` answers `task ID is gone`, exit 125. If only the `.json` of a task that ran is left,
because somebody deleted the `.log`, `wait` answers the same, and `log` that there is no log.

## Pruning

Both are deleted once they are 7 days old, and so is a `.part` with the same name, the unfinished copy that a killed qrun leaves.
Pruning runs each time a task is collected.

Only qrun's own files are deleted. The whole name has to be one that qrun gives, `YYYYMMDD-HHMMSS.UUUUUUZ-ID` with `.log`, `.json` or
`.part`, and it has to be a file that belongs to you. Everything else in `logs/` stays, however old: other names, folders, links and
what a link points to, and files of another user. So `QRUN_HOME` can be a folder that has a `logs/` already. A file with another name
is not taken for a saved result either, and its number does not count for the next id. The names of a qrun from before 2026-12-24,
`YYYYMMDD-HHMMSS-ID`, stay too: other programs name their logs like that.
([Decision](../decisions/2026-12-29-only-files-with-a-name-of-qrun-are-deleted.md).)

Pruning also removes from the daemon, with its output and its environment, every
finished task that nobody collected and that ended more than 7 days ago. Until then `wait` and
`log` answer for it as usual. A queued or running task is never touched, however old.

## Works when

The tests are in `tests/integration.rs`, or in the file named before them.

"Behaviour": `output_is_saved_byte_for_byte`, `a_saved_result_needs_no_daemon`, `log_of_a_queued_job_is_empty`,
`a_log_that_is_read_does_not_change`, `a_log_is_never_held_in_memory`, `every_command_starts_the_daemon` (no log),
`a_cancelled_queued_task_is_reported_as_cancelled`, `a_job_that_never_started_is_not_reported_as_failed`,
`a_job_does_not_run_when_the_records_were_deleted`, `a_folder_for_logs_that_cannot_be_written_to_hides_no_result`.

"A job that has not ended": `log_says_that_a_job_has_not_ended`,
`a_job_that_ends_while_log_runs_is_not_called_running`. That a job can be called running for a moment after its
end is not tested.

"A job that empties its own log": `only_linux_lets_a_job_empty_its_own_log`,
`only_linux_lets_a_message_take_the_place_of_other_output`. What Linux does without qrun is not tested: it was run by
hand for the [decision](../decisions/2026-12-24-a-job-can-empty-its-own-log-on-linux.md).

"Saved files": `a_result_says_how_long_the_job_has_waited_and_run` (the name and every field),
`every_task_has_an_id_and_saved_files_of_its_own`, `a_job_that_never_started_is_not_reported_as_failed` (`reason`),
`a_cancelled_queued_task_is_reported_as_cancelled`, `saved_results_do_not_depend_on_the_time_zone`,
`a_waiter_does_not_report_the_result_of_another_task`,
`a_new_folder_for_logs_is_private_and_an_existing_one_is_not_changed`,
`a_finished_job_is_collected_without_a_second_copy` (also the time and the mode),
`a_saved_log_does_not_change_when_a_detached_process_goes_on_writing`, `a_log_whose_result_was_not_saved_yet_is_not_lost`. In `src/cmd.rs`:
`names_of_saved_results_ignore_the_time_zone_and_sort_by_creation`.

"Result words": `cancel_says_that_a_job_had_already_ended`, `a_cancelled_queued_task_is_reported_as_cancelled`,
`a_job_that_never_started_is_not_reported_as_failed`, `a_job_does_not_run_when_the_records_were_deleted`,
`a_result_that_could_not_even_be_noted_is_unknown`. In `src/pueue.rs`: `every_result_has_a_word_and_an_exit_code`.

"Which task": `wait_and_log_say_which_task_a_saved_result_belongs_to`, `no_code_in_a_name_or_a_command_reaches_the_terminal`,
`wait_log_and_cancel_leave_a_later_job_alone`, `the_newest_of_several_saved_results_with_one_id_counts`,
`a_result_whose_log_was_deleted_is_gone`.

"Pruning": `saved_files_are_deleted_after_a_week`, `files_that_qrun_did_not_write_stay`,
`a_finished_task_that_nobody_collected_is_removed_after_a_week`,
`pruning_leaves_queued_and_running_tasks_alone_however_old`. In `src/cmd.rs`:
`only_a_task_that_ended_more_than_a_week_ago_is_old`, `only_a_name_that_qrun_gives_is_a_saved_file`. In `src/daemon.rs`:
`a_file_of_another_user_is_not_our_own`.
