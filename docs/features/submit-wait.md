# submit and wait

`qrun submit [-g GROUP] [-C DIR] -- CMD...`
`qrun wait ID [--tail N]`

For jobs whose wait would not fit inside a harness's limit for one command: `submit`
queues and returns at once, `wait` blocks until the task is done.

## submit

- Queues exactly as [run](run.md) does, dedupe included.
- Prints only the task id on stdout. The id never comes to mean another task
  ([architecture](../architecture.md), "Task identity"). The stderr note is written before it.
- To stderr, the same notes as `run`: `qrun: queued task ID in group GROUP, N ahead` or the
  "attached" note, and the one on a result that nobody has read. (Human, 2026-12-24.) `N ahead` helps an
  agent to choose between waiting and coming back later.
- Input that the job would not get, such as a here-document, is refused or noted as in `run` ([run](run.md), "Standard input").
- Exit 0.
- As process 1 of a container it queues nothing, unless a daemon outside can be reached: one line, exit 125. The daemon and the
  job would be killed when `submit` ends ([daemon](daemon.md), "How it is launched").

## wait

- Blocks until task ID is done, then prints the same header, tail and result line as
  `run`, and exits with the job's exit code. Several waits on one task all get its result.
- If the log or the result cannot be saved, it says so in one line on stderr, and the report and the exit code are as always
  ([daemon](daemon.md), "When the queue cannot be saved").
- On a task that was already collected, it answers from the saved result of that
  task, whoever collected it, and says so in one line first: see "Which task" in
  [log](log.md). That needs no daemon ([daemon](daemon.md), "Errors").
- Under Gemini CLI it says every 4 minutes that it still waits, as `run` does: see "Under Gemini CLI" in
  [run](run.md).
- When SIGTERM, SIGINT or SIGHUP stops it, it says that its task goes on and ends by that signal, as `run` does: see "When it is
  stopped" in [run](run.md). It does so once it has seen the task in the daemon, so not for an id that it has not found yet, or
  for a saved result.
- When an error ends it, for example because the daemon is frozen, the line ends as that of `run` does: `task 12 may still run or have
  ended, so do not run its command again: qrun wait 12 prints its result` ([run](run.md), "Errors"). It does so once it has seen the
  task in the daemon. For an id that it has not found yet, which may never have been given, it prints only the error.
- On a task that is cancelled while this `wait` blocks: see [cancel](cancel.md).
- Inside a job, on a task that could only end after that job: one line, exit 125. It names the state of the
  task, which goes on, and says that `qrun wait ID` prints its result once this job has ended. See
  "Inside a job" and "Two jobs that wait for each other" in [run](run.md).
- On an id with no live task and no saved result:
  `qrun: task ID is gone (cancelled or already removed?)`, exit 125.
- The same, when a queue file that could not be read was kept in the daemon's directory
  ([daemon](daemon.md), "After an upgrade"): the task may have been in it, which qrun cannot look up. PATH is a
  pattern for all such files, `.../state.json.unreadable-*`. An id that was never given gets the line above.
  `qrun: task ID is gone and may have run: it was cancelled, already removed, or in a queue that could not be
  read, kept as PATH`, exit 125.

## Intended use by an agent

One `submit`, then one `wait` started as a background command. One wait per task; no
polling.

## Works when

The tests are in `tests/integration.rs`. What both share with `run` (the queueing, the notes, the report) is under
"Works when" in [run](run.md).

"submit": `submit_then_wait_and_dedupe`, `a_script_on_standard_input_is_refused`, `a_submit_that_would_take_the_daemon_with_it_is_refused`, `submit_writes_its_note_before_the_id`,
`the_queued_note_says_how_many_are_ahead`, `the_attached_note_says_whether_the_job_has_started`,
`a_result_that_nobody_has_read_is_named`, `a_bad_directory_is_one_line_and_queues_nothing`. That an id never comes to
mean another task: `every_task_has_an_id_and_saved_files_of_its_own`,
`ids_go_on_after_a_cancel_and_a_restart_of_the_daemon`,
`a_deleted_memory_of_ids_loses_no_job_and_gives_no_id_twice`,
`a_lock_file_deleted_while_it_is_held_lets_no_second_command_in`,
`a_lock_file_deleted_while_a_command_waits_for_it_lets_no_second_command_in` (both also that the same command runs once),
`an_id_does_not_come_back_after_the_last_one_could_not_be_written`,
`a_task_that_qrun_did_not_queue_shares_no_id`, `an_id_that_cannot_be_written_down_queues_nothing`.

"wait": `submit_then_wait_and_dedupe`, `several_waiters_all_get_the_result`,
`run_and_wait_return_within_a_second_of_the_end`, `a_report_has_at_most_25000_characters_by_default` (`--tail`),
`wait_log_and_cancel_leave_a_later_job_alone`, `a_job_that_an_attached_run_collected_keeps_its_id`,
`wait_and_log_say_which_task_a_saved_result_belongs_to`, `a_saved_result_needs_no_daemon`,
`a_log_or_result_that_cannot_be_saved_leaves_the_task_in_the_daemon`,
`a_wait_that_gives_up_speaks_only_of_a_task_that_it_has_seen`,
`a_cancelled_queued_task_is_reported_as_cancelled`, `a_wait_that_would_never_end_is_refused`,
`a_stopped_run_or_wait_says_that_its_job_goes_on`, `a_line_that_cannot_be_written_keeps_no_stopped_wait`,
`a_job_and_the_task_it_attached_to_do_not_wait_for_each_other`, `every_command_starts_the_daemon` (an id that was
never given), `a_queue_file_that_cannot_be_read_is_kept_and_named_once`.

"Intended use by an agent" is advice, and states nothing that qrun does.
