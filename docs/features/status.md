# status

`qrun status [--json]`

Shows the tasks that are queued or running. Finished tasks are not shown.

## Table

Columns: `ID GROUP STATE WAITED RAN DIR COMMAND`. Group is cut to 8
characters, the directory to 28 (with the home directory shown as `~`), the command to
60. Each task has one line: a newline in a command is shown as a space. `RAN` is `-` for a task that has not started. `WAITED` for a queued task counts up
to now.

Empty queue: `qrun: queue empty`.

## A repeated check

(Human, 2026-12-24, [decision](../decisions/2026-12-24-status-repeat-check.md).)
Agents tend to poll `status` instead of waiting. To make a poll cheap and pointless,
`status` prints only this line, exit 0:

```
qrun: 1 running, 2 queued, no change since 20s ago; do not poll, a wait returns when its task is done
```

The counts tell an agent that asks for the first time how busy the queue is, because the previous call
may have been another agent's ([decision](../decisions/2026-12-24-review-pack-recommendations.md)). There
is one for each state that occurs, in the order running, queued, paused, stashed. With no task the line
begins `qrun: queue empty, no change since`.

It is printed when all of these hold:

1. stdout is not a terminal (a person at a terminal always gets the table; see "Under Gemini CLI" for the
   one exception);
2. the queued and running tasks, and the state of each, are the same as at the
   previous `status` call, by any caller;
3. that call was less than 5 minutes ago.

Otherwise the table is printed as usual, on stdout like the line itself.

Details ([decision](../decisions/2026-12-24-milestone-1-details.md)):

- "The previous call" is the last call that printed the table (or `queue empty`), from
  a terminal or not. A call answered with the one line does not count, so with nothing
  changing the table is still printed once every 5 minutes, and the time in the line
  is how long ago the table was last printed, in the duration format used elsewhere.
- A table that could not be printed, or whose reader had gone away, does not count.
- A task is the same task when id and creation time match. Queued,
  running, paused and stashed tasks count; finished ones do not.
- Exactly 5 minutes, or a remembered time in the future, prints the table.
- If the state file cannot be written, nothing is said. If the daemon cannot be
  started, the file is left alone.

An empty queue counts as a state like any other: the first call prints
`qrun: queue empty`, a repeat prints the line above. `status --json` is never affected
and does not count as a previous call. The previous answer is remembered in
`<cache>/status-last` (see [architecture](../architecture.md)); if that file is missing
or unreadable, the table is printed.

### Under Gemini CLI

(To be built in milestone 3, `2026-12-24-gemini-cli-wait-and-status.md`.) Where `GEMINI_CLI` is `1`, a
terminal does not count as one for condition 1, because Gemini CLI runs its commands in a pseudo-terminal.
All other conditions hold as they are.
(Human, 2026-12-24, [decision](../decisions/2026-12-24-gemini-cli-exceptions.md).)

## JSON

`--json` prints one array of objects: `id`, `group`, `state`, `waited_s`, `ran_s`,
`dir`, `command`. Nothing is cut. An empty queue prints `[]`.

## States

`queued`, `running`, `paused`, `stashed` (pueue's states, in lower case).

## Errors

The daemon cannot be started or reached: one line, exit 2 (see [daemon](daemon.md)). `status` never says that the
queue is empty then, because only the daemon knows.

## Works when

The tests are in `tests/integration.rs`, or in the file named before them.

"Table" and "States": `the_table_has_a_line_for_each_task_and_the_json_all_of_it`,
`status_has_one_line_for_a_command_with_newlines`, `status_of_an_empty_queue_is_not_repeated` (the empty queue),
`status_says_no_change_until_a_task_changes` (a finished task is not shown).

"A repeated check": `status_says_no_change_until_a_task_changes`,
`status_prints_the_table_again_after_five_minutes`, `status_of_an_empty_queue_is_not_repeated`,
`status_json_is_always_full_and_does_not_count`, `status_prints_the_table_if_the_last_answer_cannot_be_read`,
`a_terminal_gets_the_table_every_time`, `the_other_commands_say_nothing_when_stdout_is_closed` (a table that nobody
has seen), `a_status_without_a_daemon_says_nothing_about_the_queue` (the file is left alone). In
`src/status_last.rs`: `a_terminal_always_gets_the_table`, `only_the_last_five_minutes_count`,
`any_difference_in_the_tasks_counts`, `only_states_that_occur_are_counted_and_running_comes_first`. "Under Gemini
CLI" is not built yet.

"JSON": `the_table_has_a_line_for_each_task_and_the_json_all_of_it`, `submit_then_wait_and_dedupe` (the empty queue).

"Errors": `a_status_without_a_daemon_says_nothing_about_the_queue`, `a_daemon_that_cannot_be_started_is_one_line`.
