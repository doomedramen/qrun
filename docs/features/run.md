# run

`qrun run [-g GROUP] [--tail N] [-C DIR] -- CMD...`

Queues a command, waits for it, prints the tail of its output, and exits with the
job's exit code. This is the main command.

## Behaviour

1. The job runs in the caller's directory, or `-C DIR`, with the caller's environment
   (`CARGO_TARGET_DIR` and the like pass through). A variable whose name or value is not
   UTF-8 is left out, without a message: the daemon cannot take it. The job's input is
   empty: what is piped into `qrun run` does not reach it.
2. Arguments are shell-quoted, so `qrun run -- sh -c 'echo "a b"'` arrives as
   written.
3. To stderr: `qrun: queued task ID in group GROUP`.
4. It blocks until the job is done, queue time included, and returns within 1 second of
   its end.
5. To stdout: a header line, the last N lines of output (default 60), then the result
   line.

## Output

Header, one of:

- `qrun: no output`
- `qrun: 1 line` / `qrun: K lines` when everything is shown
- `qrun: last N of K lines, full log PATH` when output was cut

Result line:

```
qrun: task 12 ok (exit 0), waited 3m12s, ran 4m05s, log /Users/me/.cache/qrun/logs/20261218-211500.482913Z-12.log
```

At most 500 characters of a line are printed. A longer one ends in ` [N more characters]`, and the
header then names the full log also when no line was left out:
`qrun: K lines, long lines cut, full log PATH`. Of a line that was overwritten with `\r`, as a
progress bar does, only the last text written over it is printed; a line that ends in `\r\n` is whole.
The saved log keeps every byte.

`waited` is time in the queue; `ran` is the job's run time. The result word
is `ok` for exit 0 and otherwise names what happened (failed, killed and so on). The
result line is green on exit 0 and red otherwise, when colour is on.

## Dedupe

The same command line, directory and group as a task that is queued or running means
attach to that task and do not queue a copy. To stderr:
`qrun: identical command already queued or running, attached to task ID`.

## Inside a job

A job that queues a command in its own group and waits for it would wait for itself. So inside a
job, a `run` in a group that is held prints one line and exits 125, and nothing is queued:

```
qrun: task 12 already holds a place in group heavy and would wait for itself; run this command without qrun
```

- A group is held by the job itself, and by every unfinished job that this one was queued from,
  directly or through others. Once such a job has ended it holds nothing.
- `wait` inside a job answers the same for a task that is queued in a held group, and for a task
  that holds one.
- `submit`, `status` and `log` work as usual, and so do other groups and every group of another
  `QRUN_HOME`.
- A job knows what holds a group from its environment
  ([architecture](../architecture.md), "Inside a job"), so a job that clears its environment is not
  refused.

## Options

- `-g GROUP`: the queue group. Default `heavy`, or `QRUN_GROUP`. See
  [groups](groups.md).
- `--tail N`: lines to print. Default 60.
- `-C DIR`: directory to run in.

## Errors

- The daemon cannot be started or reached: one line, exit 2 (see [daemon](daemon.md)).
- Bad directory (missing, not a directory, or one that may not be entered), bad config, an error
  answer from the daemon: one line, exit 125.
- The job cannot be started when its turn comes, for example because its directory was deleted:
  the result line says `not started (exit 125)`, and a line before it gives the reason.
- If `run` itself is killed (for example by a harness timeout), the task stays queued
  or running. Running the same command again re-attaches; `qrun cancel ID` removes
  it.

## After the job

The finished task is removed from the daemon once its result is read. The full log and a
JSON result file are kept (see [log](log.md)).

## Works when

`tests/integration.rs`: `run_reports_exit_codes`, `arguments_survive_quoting`,
`tail_limits_output_and_keeps_full_log`, `caller_environment_reaches_the_job`,
`a_blocked_run_survives_a_stopped_daemon`,
`run_and_wait_return_within_a_second_of_the_end`, `a_variable_that_is_not_utf8_is_left_out`,
`a_job_that_reads_its_input_ends_at_once`,
`a_job_that_reads_its_input_only_from_a_pipe_does_not_read_it`,
`a_job_that_reads_its_input_is_reported_as_it_was_given`.

"Inside a job": `a_run_in_the_group_of_its_own_job_is_refused`,
`a_run_in_the_group_of_an_outer_job_is_refused`, `a_wait_that_would_never_end_is_refused`,
`a_job_that_has_ended_holds_nothing`, `inside_a_job_only_a_wait_for_itself_is_refused`.
