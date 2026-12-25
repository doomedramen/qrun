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
- Exit 0.

## wait

- Blocks until task ID is done, then prints the same header, tail and result line as
  `run`, and exits with the job's exit code. Several waits on one task all get its result.
- On a task that was already collected, it answers from the saved result of that
  task, whoever collected it, and says so in one line first: see "Which task" in
  [log](log.md). That needs no daemon ([daemon](daemon.md), "Errors").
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

`tests/integration.rs`: `submit_then_wait_and_dedupe`,
`submit_writes_its_note_before_the_id`, `the_queued_note_says_how_many_are_ahead`,
`a_result_that_nobody_has_read_is_named`,
`several_waiters_all_get_the_result`, `wait_log_and_cancel_leave_a_later_job_alone`,
`a_job_that_an_attached_run_collected_keeps_its_id`,
`ids_go_on_after_a_cancel_and_a_restart_of_the_daemon`,
`a_deleted_memory_of_ids_loses_no_job_and_gives_no_id_twice`,
`a_task_that_qrun_did_not_queue_shares_no_id`,
`an_id_that_cannot_be_written_down_queues_nothing`,
`a_wait_that_would_never_end_is_refused`, `a_queue_file_that_cannot_be_read_is_kept_and_named_once`,
`a_job_and_the_task_it_attached_to_do_not_wait_for_each_other`.
