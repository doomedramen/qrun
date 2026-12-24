# submit and wait

`qrun submit [-g GROUP] [-C DIR] -- CMD...`
`qrun wait ID [--tail N]`

For jobs whose wait would not fit inside a harness's limit for one command: `submit`
queues and returns at once, `wait` blocks until the task is done.

## submit

- Queues exactly as [run](run.md) does, dedupe included.
- Prints only the task id on stdout. The stderr note is written before it.
- To stderr, the same note as `run`: `qrun: queued task ID in group GROUP`, or the
  "attached" note. (Human, 2026-12-24. Not yet built: today the "queued" note is
  missing.)
- Exit 0.

## wait

- Blocks until task ID is done, then prints the same header, tail and result line as
  `run`, and exits with the job's exit code. Several waits on one task all get its result.
- On a task that was already collected, it answers from the newest saved result for
  that id. pueue reuses ids, so that result may belong to an older task; see
  "Which task" in [log](log.md) for how the output makes that visible.
- On a task that is cancelled while this `wait` blocks: see [cancel](cancel.md).
- On an id with no live task and no saved result:
  `qrun: task ID is gone (cancelled or already removed?)`, exit 125.

## Intended use by an agent

One `submit`, then one `wait` started as a background command. One wait per task; no
polling.

## Works when

`tests/integration.rs`: `submit_then_wait_and_dedupe`,
`several_waiters_all_get_the_result`.
