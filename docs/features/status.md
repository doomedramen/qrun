# status

`qrun status [--json]`, or `qrun status --watch` for a person at a terminal

Shows the tasks that are queued or running. Finished tasks are not shown.

## Table

Columns: `ID GROUP STATE WAITED RAN DIR COMMAND`. Group is cut to 8
characters, the directory to 28 columns (with the home directory shown as `~`), the command to
60 characters. A directory that is too long loses its start and begins with `…`, because git worktrees differ in the last part:
`…orktrees/fix-the-login-page`. A character that takes two columns counts as two. Each task has one line: a newline in a command is shown as a space. `RAN` is `-` for a task that has not started. `WAITED` for a queued task counts up
to now.

Empty queue: `qrun: queue empty`.

## The mark

(Human, 2026-12-26, [decision](../decisions/2026-12-26-answers-to-the-review-pack-of-milestone-2.md);
[details](../decisions/2026-12-27-the-mark-of-a-job-that-was-left.md).)
A job goes on when the `run` or `wait` of its caller is stopped. Then `(nobody waits)` stands before its command:

```
  ID GROUP    STATE     WAITED     RAN DIR                          COMMAND
  12 heavy    running     0.3s   4m10s …orktrees/fix-the-login-page (nobody waits) cargo test
```

- A queued or running job has it if somebody waited for it with `run` or `wait`, inside a job or not, each such wait was stopped by a signal,
  also by KILL, and nobody waits now.
- It says nothing about whether the job is still wanted: an agent that has reached a time limit may come back for the result.
- A new `wait` takes it away, and so does the same command with `run`, which attaches. A `submit` that attaches does not: its
  caller has the id, but does not wait yet.
- No mark is no promise that somebody waits. A job that was only submitted has none, nor one of which qrun is not sure: a job
  that an older qrun has queued, one with a wait that ended with an error, or one of which nothing could be written down. A `wait` that may not
  write there, as in some sandboxes, is seen all the same.
- A `run` or `wait` of an older qrun is not seen. If one waits for a job that this version has queued, and each wait of this version was
  stopped, the job has the mark all the same.
- It is no change for [a repeated check](#a-repeated-check), which prints the one line as before. `--watch` shows it as it comes and goes.

How qrun knows is in [architecture](../architecture.md), "Who waits for a task".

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

Where `GEMINI_CLI` is `1`, a
terminal does not count as one for condition 1, because Gemini CLI runs its commands in a pseudo-terminal.
All other conditions hold as they are.
(Human, 2026-12-24, [decision](../decisions/2026-12-24-gemini-cli-exceptions.md).)

## Watching

(Human, 2026-12-26, [decision](../decisions/2026-12-26-status-has-a-live-view-for-people.md);
[details](../decisions/2026-12-27-how-a-watch-draws-and-what-it-says.md).)
`qrun status --watch` is for a person who wants to see the queue move. It shows the date and time and below it the
[table](#table), and draws both again in place about once a second, until it is stopped with Ctrl-C. There are no keys, no scrolling
and no cancelling.

- **Who may.** If stdout is not a terminal, `GEMINI_CLI` is `1`, `TERM` is `dumb` (as in the terminals that Codex gives its
  commands), or `--json` is given too, it prints only this line on stderr, exit 125:
  `qrun: --watch is for a person at a terminal; to wait for a task: qrun wait ID`. `--help` says that it is for a person, and the
  [instructions](instructions.md) for agents do not name it.
- **The window.** The table is at the top of the window. What was there before is moved out at the top, where the terminal keeps old
  lines. A line that is too long is cut, with `…` at its end. Of tasks that do not fit, the last line says how many there are: `… 5 more`.
  A new size of the window counts from the next drawing on. An old table may stay among the lines that the terminal keeps
  when the window gets larger, so that nothing the shell has written is lost.
- **Characters.** A control character in a command, a directory or a group is shown as a space, so that it cannot change the terminal. A character that
  is not ASCII counts as two columns wide when a line is cut.
- **Its end.** It changes nothing about the terminal: no setting, no second screen, no hidden cursor. So any signal ends it as
  it ends every program, and leaves the last table with the cursor on the line below. After Ctrl-Z and `fg` it begins again at
  the top, and what the shell has written meanwhile stays among the old lines. It ends too when its window is closed.
  On macOS a program that is itself the first one in its window, without a shell, ends only when the terminal has taken all its output.
  That is so for every program, and a terminal that is closed or goes on reading lets it go.
- **The daemon.** It neither starts a daemon nor keeps an idle one alive, takes no lock and writes no file. Without a daemon it shows
  `qrun: queue empty (no daemon)`, and goes on when one starts. Jobs that a stopped daemon has left in the queue are not
  shown before the next command starts one. If the daemon does not answer, it says so in the place of the
  table, `qrun: the daemon does not answer: REASON`, and asks again. Any other error, such as a daemon of another version that it cannot talk to,
  ends it with the error below the last table and the exit code of `status`.
- **Other callers.** It is no previous call for [a repeated check](#a-repeated-check).

## JSON

`--json` prints one array of objects: `id`, `group`, `state`, `waited_s`, `ran_s`,
`dir`, `command`. Nothing is cut. [The mark](#the-mark) is not in it: a script that cancels every job with it would end some that
their agents come back for. An empty queue prints `[]`.

## States

`queued`, `running`, `paused`, `stashed` (pueue's states, in lower case).

## Errors

The daemon cannot be started or reached: one line, exit 2 (see [daemon](daemon.md)). `status` never says that the
queue is empty then, because only the daemon knows. `--watch` is different ("Watching").

## Works when

The tests are in `tests/integration.rs`, or in the file named before them.

"Table" and "States": `the_table_has_a_line_for_each_task_and_the_json_all_of_it`,
`status_has_one_line_for_a_command_with_newlines`, `status_of_an_empty_queue_is_not_repeated` (the empty queue),
`status_says_no_change_until_a_task_changes` (a finished task is not shown). In `src/fmt.rs`:
`a_directory_loses_its_start_and_fills_its_columns`.

"The mark": `a_job_is_marked_once_each_wait_for_it_was_stopped` (also that a submitted job has none, and that a new `wait` or an attached
`run` takes it away), `a_wait_inside_a_job_counts_like_any_other`, `a_job_of_which_nothing_is_known_gets_no_mark` (that of an
older qrun), `a_wait_that_ends_with_an_error_leaves_no_mark`, `a_wait_that_can_write_nothing_down_is_seen_all_the_same`,
`a_wait_in_another_pid_namespace_is_seen` (Linux), `the_mark_is_no_change_for_a_repeated_status`,
`a_watch_shows_the_mark_as_it_comes_and_goes`. Not tested: a wait of an older qrun, because the tests have only this version; it was tried
by hand with both.

"A repeated check": `status_says_no_change_until_a_task_changes`,
`status_prints_the_table_again_after_five_minutes`, `status_of_an_empty_queue_is_not_repeated`,
`status_json_is_always_full_and_does_not_count`, `status_prints_the_table_if_the_last_answer_cannot_be_read`,
`a_terminal_gets_the_table_every_time`, `the_other_commands_say_nothing_when_stdout_is_closed` (a table that nobody
has seen), `a_status_without_a_daemon_says_nothing_about_the_queue` (the file is left alone). In
`src/status_last.rs`: `a_terminal_always_gets_the_table`, `only_the_last_five_minutes_count`,
`any_difference_in_the_tasks_counts`, `only_states_that_occur_are_counted_and_running_comes_first`.

"Under Gemini CLI": `a_terminal_of_gemini_cli_gets_the_one_line_for_a_repeated_status`.

"Watching": `a_watch_draws_the_table_of_status_again_in_place` (also keys and control characters), `a_watch_is_for_a_person_only`,
`a_watch_fits_the_window_also_when_that_changes`, `a_watch_leaves_the_last_table_and_the_terminal_as_it_was`,
`a_watch_that_goes_on_after_a_stop_keeps_what_the_shell_has_written`, `a_watch_neither_starts_a_daemon_nor_keeps_one_alive`,
`a_watch_goes_on_when_the_daemon_does_not_answer_for_a_while`, `an_error_ends_a_watch_below_its_last_table`,
`a_watch_is_no_previous_call_of_status`. In `src/watch.rs`: `a_line_takes_one_row_whatever_is_in_it`,
`a_low_window_says_how_many_tasks_are_left_out`, `only_a_window_that_grows_can_show_old_lines_again`. Not tested: Ctrl-Z itself, because it needs
a shell with job control; the test sends STOP and CONT, and it was tried by hand in one.

"JSON": `the_table_has_a_line_for_each_task_and_the_json_all_of_it`, `a_job_is_marked_once_each_wait_for_it_was_stopped` (no mark), `submit_then_wait_and_dedupe` (the empty queue).

"Errors": `a_status_without_a_daemon_says_nothing_about_the_queue`, `a_daemon_that_cannot_be_started_is_one_line`.
