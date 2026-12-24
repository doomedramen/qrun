# submit and wait

`qrun submit [-g GROUP] [-C DIR] -- CMD...`
`qrun wait ID [--tail N]`

For jobs whose wait would not fit inside a harness's limit for one command: `submit`
queues and returns at once, `wait` blocks until the task is done.

## submit

- Queues exactly as [run](run.md) does, dedupe included.
- Prints only the task id on stdout. The id never comes to mean another task
  ([architecture](../architecture.md), "Task identity"). The stderr note is written before it.
- To stderr, the same note as `run`: `qrun: queued task ID in group GROUP`, or the
  "attached" note. (Human, 2026-12-24. Not yet built: today the "queued" note is
  missing.)
- Exit 0.

## wait

- Blocks until task ID is done, then prints the same header, tail and result line as
  `run`, and exits with the job's exit code. Several waits on one task all get its result.
- On a task that was already collected, it answers from the saved result of that
  task, whoever collected it, and says so in one line first: see "Which task" in
  [log](log.md).
- On a task that is cancelled while this `wait` blocks: see [cancel](cancel.md).
- On an id with no live task and no saved result:
  `qrun: task ID is gone (cancelled or already removed?)`, exit 125.

## Intended use by an agent

One `submit`, then one `wait` started as a background command. One wait per task; no
polling.

## Works when

`tests/integration.rs`: `submit_then_wait_and_dedupe`,
`several_waiters_all_get_the_result`, `wait_log_and_cancel_leave_a_later_job_alone`,
`a_job_that_an_attached_run_collected_keeps_its_id`,
`ids_go_on_after_a_cancel_and_a_restart_of_the_daemon`,
`a_deleted_memory_of_ids_loses_no_job_and_gives_no_id_twice`,
`a_task_without_a_number_goes_by_its_id_in_pueue`,
`an_id_that_cannot_be_written_down_queues_nothing`.
