# run

`qrun run [-g GROUP] [--tail N] [-C DIR] -- CMD...`

Queues a command, waits for it, prints the tail of its output, and exits with the
job's exit code. This is the main command.

## Behaviour

1. The job runs in the caller's directory, or `-C DIR`, with the caller's environment
   (`CARGO_TARGET_DIR` and the like pass through). A variable whose name or value is not
   UTF-8 is left out, without a message: the daemon cannot take it. The job's input is
   empty: nothing that is given to `qrun run` as input reaches it ("Standard input").
   - Added to its environment are `PUEUE_GROUP` and `PUEUE_WORKER_ID`, which pueue sets, and `QRUN_HOLDERS`
     ([architecture](../architecture.md), "Inside a job"). On Linux also `QRUN_FOLDER`, which says for the next daemon which folder the job was queued from
     ([daemon](daemon.md#containers-and-sandboxes-that-share-a-queue)).
   - The caller's umask, nice value and limits (`ulimit`) do not reach it. It has those of the daemon
     ([daemon](daemon.md), "Starting"). A job that needs others sets them itself:
     `qrun run -- sh -c 'umask 077; CMD'`.
2. Arguments are shell-quoted, so `qrun run -- sh -c 'echo "a b"'` arrives as
   written. The shell that runs the line is `/bin/sh`, whatever the caller's `PATH` holds. So
   `qrun run -- A=1 CMD` sets a variable for `CMD`, and the builtins of the shell work as commands.
   - The value may be any text: `qrun run -- RUSTFLAGS="-C target-cpu=native" CMD`. In each `NAME=value` before
     the command only the value is quoted, and nothing in it is run or replaced by the shell. `NAME` has ASCII
     letters, digits and `_`, and does not begin with a digit.
   - The first argument that is not of this form is the command. It and all after it are quoted as a whole, so
     `qrun run -- echo A='x y'` prints `A=x y`.
   - Without a command after them, all are quoted as a whole: `qrun run -- 'A=1 make'`, a command line in one
     argument, ends with `command not found`, exit 127, and not with a success that ran nothing.
     Only `qrun run -- A=1`, which needs no quotes, does nothing and ends with exit 0.
     ([Decision](../decisions/2026-12-29-a-variable-counts-only-before-a-command.md).)
   - A program whose own name has the form `NAME=value` needs its path: `./A=1`.
   A command that begins with `-` or `+` is a command of that name too, not options for the shell: `qrun run -- -g gpu true`
   ends with a line like `-g: command not found`, exit 127.
   How long the line can be: "A command that is too long".
   - An unquoted `&&`, `||`, `;` or `|` never reaches qrun: the caller's shell ends the command there. So `qrun run -- cd DIR && CMD` queues only
     `cd DIR`, which ends with exit 0, and CMD runs outside the queue. qrun cannot see it and says nothing; the README, [Using qrun](../using.md#how-a-job-runs)
     and the [block for agents](instructions.md) warn of it.
3. To stderr: `qrun: queued task ID in group GROUP, N ahead`. `N` is the number of unfinished jobs of the
   group, running or queued, that come before this one. Without `, N ahead` the job starts at once: there
   are fewer such jobs than the group's limit. `GROUP` is on one line and cut to 60 characters.
   ([Decision](../decisions/2026-12-24-details-of-the-notes.md).)
4. It blocks until the job is done, queue time included, and returns within 1 second of
   its end.
5. To stdout: a header line, the last N lines of output (default 60), then the result
   line.

## Output

Header, one of:

- `qrun: no output`
- `qrun: 1 line` / `qrun: K lines` when everything is shown
- `qrun: last N of K lines` when lines were left out
- `qrun: K lines, long lines cut` when only long lines were cut

The path of the full log is in the result line, and only there.

Result line:

```
qrun: task 12 ok (exit 0), waited 3m12s, ran 4m05s, log /Users/me/.cache/qrun/logs/20261218-211500.482913Z-12.log
```

At most 500 characters of a line are printed. Of a longer one these are the first 250 and the last 250,
with ` [N more characters] ` between them. It is printed without its colour codes and other codes for the
terminal, which do not count, so it cannot change how the lines after it look; if its text then fits, all of
it is printed. One of the codes left out may have ended a colour, or another character set, that a printed line
before it had begun. So if both had codes, the line ends with the codes that take colours, styles and the
character set back (`ESC ( B`, `\x0f`, `ESC [ 0 m`).
([Decision](../decisions/2026-12-24-how-a-cut-line-looks.md),
[amended](../decisions/2026-12-24-what-a-report-leaves-out.md).)

If NUL bytes stand side by side anywhere in the log, no NUL byte is printed, and one line after the header says
so. On Linux it also says what they can mean: a job that emptied its own log leaves them
([log](log.md), "A job that empties its own log"). On macOS the line ends after `left out`.

```
qrun: 3888 NUL bytes left out; if the job wrote to /dev/stderr or /dev/stdout with > or tee, the output before that is lost (>&2 is safe)
```

Of a line that was overwritten with `\r`, as a progress bar does, only the last text written over it is
printed; a line that ends in `\r\n` is whole. Codes for the terminal overwrite nothing: if only they come after the
`\r`, the text stays and they are printed after it, as `git diff --color=always` needs it for a file with Windows line
ends. A code that erases the line (`ESC [ K`, `ESC [ 2 K`, and the same with `J`) does overwrite it, as on a
terminal. Here, too, a code that is not printed may have ended a colour. So
if the overwritten text had codes, and a printed line before it as well, the same three codes stand before the
last text. The codes of the last text itself are printed and count.
([Decision](../decisions/2026-12-24-an-overwritten-line-takes-back-colours.md),
[amended](../decisions/2026-12-29-codes-alone-overwrite-nothing.md).)
The saved log keeps every byte, unless the job empties it itself,
as `> /dev/stderr` does on Linux ([log](log.md), "A job that empties its own log").

Without `--tail`, all that `run` or `wait` prints to stdout, header and result line included, has at
most 25,000 characters, counted in UTF-16 units: Claude Code shows about 30,000 characters and does not
say how it counts them, and a text never has fewer UTF-16 units than code points. If the last 60 lines do
not fit, the oldest are left out, and the header counts those that are shown. With `--tail N` the caller has chosen the size: N lines are printed, long
lines cut as always. ([Decision](../decisions/2026-12-24-limit-on-the-whole-report.md).)

A log is read in pieces, so its size does not matter for the memory qrun needs.

`waited` is time in the queue; `ran` is the job's run time. `ran` is up to 0.3 seconds too long, because the
daemon looks for finished jobs every 300 ms: a job that does nothing shows `ran 0.3s`. To time something
short, measure inside the job. On macOS the first start of a new or changed program is part of `ran`, too: the system scans the
file first, and until that is done the program does not begin. Mostly that takes milliseconds, on a busy Mac it can take minutes (one scan
of 137 s was logged). `run` goes on waiting, and `cancel` ends such a job as any other. The result word
is `ok` for exit 0 and otherwise names what happened: [log](log.md), "Result words", lists them all. The
result line is green on exit 0 and red otherwise, when colour is on.

`killed (exit 137)` does not say who ended the job. It can be:

- a `cancel`;
- any signal that ended the first process of the job, also one that the job caused itself, such as a segfault
  or an abort, or one from the system when memory ran out. Which signal it was is not known: the exit code is
  137 for all of them;
- on macOS, the system: if something in the job is stopped (SIGSTOP) when a process of the job whose parent has already
  ended ends too, macOS can send SIGHUP to the whole job. `git commit` can leave such a process behind; with
  `-c maintenance.auto=false` it does not;
- the end of the daemon while the job ran ([daemon](daemon.md)).

If a signal ends a program that a shell waits for, and not the shell, the exit code is that of the shell, 128
plus the signal: `failed (exit 139)` after a segfault, `failed (exit 137)` after a SIGKILL. That holds for a
program that a script starts. With `dash` as `/bin/sh`, as on Ubuntu, it holds for the command itself too: there the
shell that runs the line stays, so a segfault of the job is `failed (exit 139)`, where macOS says `killed (exit 137)`.
A `cancel` ends the shell too, and is `killed` everywhere.

## Dedupe

The same command line, directory and group as a task that is queued or running means
attach to that task and do not queue a copy. The environment is not compared. To stderr, for a job that
has started and for one that has not:

```
qrun: identical command already running for 3m05s, attached to task 12; may miss edits since it began
qrun: identical command already queued, attached to task 12, 3 ahead
```

A job reads each file when it gets to it. So after an edit the result of a job that runs can be of the old files, the new
ones or a mix, and the first note says so. A job that is still queued has all edits made before the call, and needs no such
words. `, 3 ahead` is as in "Behaviour".
(Human, 2026-12-24, [decision](../decisions/2026-12-24-review-pack-recommendations.md); the words by an agent, 2026-12-30,
[decision](../decisions/2026-12-30-the-note-says-what-a-job-may-miss.md).)

A job that the daemon could not save is attached to only once it can be ([daemon](daemon.md), "When the queue cannot be
saved").

## A result nobody has read

When a harness kills `run`, the job goes on, and its result may stay unread. If a new job is queued while
the daemon holds a finished one with the same command, directory and group that nobody has collected, one
more line follows the "queued" note on stderr:

```
qrun: task 12, the same command, finished 2m05s ago; qrun wait 12 prints its result
```

The new job is queued all the same. Of several such results the newest is named. Nothing is said when a
newer job with the same command, directory and group has been collected since. One that was cancelled
before it ran does not count as newer: it never ran.
(Human, 2026-12-24; [details](../decisions/2026-12-24-details-of-the-notes.md).)

## Inside a job

A job that queues a command in its own group and waits for it would wait for itself. So inside a
job, a `run` in a group that is held prints one line and exits 125, and nothing is queued. The line names the
job that holds the group and what can be done instead. The first is for a group that the job itself holds,
the second for one held by a job that this one was queued from:

```
qrun: task 12, the job this command runs in, already holds a place in group heavy; run this command without qrun
qrun: task 12, which the job of this command was queued from, already holds a place in group heavy; queue this command with qrun submit, which does not wait
```

The second does not say to run the command without qrun, because task 12 may go on meanwhile and the two would
overlap. If task 12 waits for this job, the line is the one under "Two jobs that wait for each other".

A refused `wait`, and a refused `run` whose command is already queued or running, end in another way, so that
nobody runs that command a second time. The state is the one in [status](status.md):

```
qrun: task 12, the job this command runs in, already holds a place in group heavy; task 13 is still queued: once this job has ended, qrun wait 13 prints its result
qrun: task 12, the job this command runs in, already holds a place in group heavy; the same command is already task 13, still queued: once this job has ended, qrun wait 13 prints its result
```
([Decision](../decisions/2026-12-24-what-a-refused-command-is-told.md).)

- A group is held by the job itself, and by every unfinished job that this one was queued from,
  directly or through others. Once such a job has ended it holds nothing.
- `wait` inside a job answers the same for a task that is queued in a held group, and for a task
  that holds one.
- `submit`, `status` and `log` work as usual, and so do other groups and every group of another
  `QRUN_HOME`.
- A job knows what holds a group from its environment
  ([architecture](../architecture.md), "Inside a job"), so a job that clears its environment is not
  refused.

## Two jobs that wait for each other

Two jobs that were queued separately can wait for each other: one in `heavy` calls `run -g gpu`, and one
in `gpu` calls `run -g heavy`. The first of the two calls waits as usual. The second would close the
circle, so it prints one line and exits 125, and nothing is queued:

```
qrun: task 12 waits for task 14, the job this command runs in, and they could wait for each other for ever; run this command without qrun
```

Task 14 then goes on, and once it has ended, so can task 12. A refused `wait`, and a `run` of a command that is
already queued or running, end as under "Inside a job".
([Decision](../decisions/2026-12-24-refuse-the-wait-that-closes-a-circle.md),
[corrected](../decisions/2026-12-24-what-a-refused-command-is-told.md).)

- The same holds for a `run` that attaches to a task which waits for this job, for a `run` in the group of
  a job that has attached to this one, for `wait`, and for a circle of more than two jobs.
- A call is refused only if it closes the circle. While a place in the group is free, or is held by a job
  that can still end, it waits as usual.
- A job counts as waiting while a `run` or `wait` in it goes on. One that was killed counts no longer.
- So a call can be refused although both jobs would have ended. qrun cannot see that a job goes on without a
  `run` that it left in the background (`qrun run -g gpu -- CMD & sleep 4`), nor that a `run` has a time limit
  (`timeout 60 qrun run ...`) and will give up. The same goes for the refused call itself.
- Not noticed, so that the jobs stand still until one is cancelled: a circle through jobs of two
  `QRUN_HOME`s, one with a job that clears its environment or runs an older qrun, and one that a lowered
  limit closes.

## When it is stopped

A `run` or [wait](submit-wait.md) that gets SIGTERM, SIGINT (Ctrl-C) or SIGHUP, for example at the time limit of a harness, prints
one line on stderr. Its job is not touched:

```
qrun: stopped waiting; task 12 goes on: qrun wait 12 prints its result, qrun cancel 12 ends it
```

- It then ends by the same signal, so a shell sees 143, 130 or 129.
- The line never holds up the end. If stderr takes nothing at that moment, such as a full pipe that nobody reads, there is no line.
  If another process fills stderr in the very moment of the write, `run` ends without the line after one second, or two at most.
- If `run` itself gets no time for that second, as on a busy machine, and stderr takes the line then, it has one more second to write it.
- A second signal does not cost the line. If it is a different one and comes in the same moment, `run` ends by one of the two.
- The line comes from the moment when `run` knows its task, queued or attached to, until it begins to print the result. If the job
  has just ended, `qrun wait 12` has its result all the same. Before and after that, a signal ends `run` without a word.
- A signal that was ignored when `run` started, as SIGHUP is under `nohup`, stays ignored.
- As process 1 of a container, `run` goes on after such a signal, without a word: the system keeps from process 1 every signal
  that it does not handle, and would end the job with it.
- SIGKILL cannot be noticed, so there is no line.

The line is wrong where the job ends with the command after all: in a container or sandbox that has the daemon inside and ends with
this command, although `run` is not process 1 there. qrun cannot tell that.

(Human, 2026-12-26, [decision](../decisions/2026-12-26-answers-to-the-review-pack-of-milestone-2.md);
[details](../decisions/2026-12-27-when-a-stopped-wait-says-that-its-job-goes-on.md).)

## Under Gemini CLI

Gemini CLI cancels a command that prints nothing for 5 minutes. So where `GEMINI_CLI` is `1`, `run` and [wait](submit-wait.md) print one line
on stderr after every 4 minutes of waiting:

```
qrun: task 12 still queued, 2 ahead
qrun: task 12 still running, 4m10s
```

`, 2 ahead` is as in "Behaviour"; the time is how long the job has been running. Everywhere else, also with
another value of the variable, `run` and `wait` are silent until the job is done.

The line never holds up or ends the wait, and changes neither stdout nor the exit code. If stderr takes nothing at that
moment, such as a full pipe that nobody reads, the line comes once it does. If stderr is gone or cannot be written, nothing
is said about that.
(Human, 2026-12-24, [decision](../decisions/2026-12-24-gemini-cli-exceptions.md).)

## Options

- `-g GROUP`: the queue group. Default `heavy`, or `QRUN_GROUP`. An empty name is an error. See
  [groups](groups.md).
- `--tail N`: lines to print. Default 60, or fewer where these are too long ("Output").
- `-C DIR`: directory to run in.

## Standard input

A job gets no input, so a script that is given to `run` or `submit` that way would never run, and the job would end with exit 0
all the same. So both look at their own input first, before they take the lock or start a daemon. They take nothing from it.
([Decision](../decisions/2026-12-29-a-script-on-standard-input-is-refused.md).)

- **All of it is there**: a file with something left to read, or a pipe or socket that holds data and that nobody can write to any more. A
  here-document is one or the other, depending on the shell. Nothing is queued, also where the same command is in the queue already, and the exit code is 125:

  ```
  qrun: not queued: a job gets no input, but this command was given some: put a script into a file and run that, or add </dev/null if the input is not for the job
  ```

  This includes input that was meant for somebody else: the list of a `while read` loop, what git gives to a `pre-push` hook, the JSON that an agent such as Claude Code gives to its hooks, or the rest of a
  script that a shell reads from its input. The `</dev/null` goes to the call of qrun there.
- **A pipe or socket that holds data and still has a writer**: some harnesses keep one shell and write their commands to its input, and what
  waits there is then the next one. The job is queued, and after the first note comes, on stderr:

  ```
  qrun: the job does not get the input that waits here: a script goes into a file; </dev/null if it is not for the job
  ```

- **Anything else** is not worth a word: a terminal, `/dev/null`, a closed input, an empty file, or a pipe or socket without data.

A pipe or socket that is still open is looked at for 0.1 s, and holds up the command by no more than that. What its writer sends later is not noticed:
`slow | qrun run -- bash -s` can still end with exit 0 for a script that never ran, with the second line or, if nothing came in that time, without a word.

A script larger than the pipe holds (64 KiB on macOS and on Linux), from `cat big |` or from a here-document in dash, is not refused either: its writer
waits until somebody reads. The job runs without the script, can end with exit 0, and only the second line says so. A harness that writes a call with a
long text behind the command leaves the same full pipe, and there the call is right
([decision](../decisions/2026-12-30-a-full-pipe-is-no-reason-to-refuse.md)).

## A command that is too long

The shell gets the whole command as one string, with its quoting, and the system can refuse that string
where it takes the same command as separate arguments. So a command can be too long for qrun and still run
without it:

- Linux: 131,071 bytes (128 KiB less one). 3,000 file names of 50 characters are more than that.
- macOS: about 1 MB (1,048,576 bytes), together with the environment.

(Tried on Linux 7.2 with pages of 4 KiB and on macOS 27.2.) `run` and `submit` queue such a command all the
same. When its turn comes it is `not started`, exit 125, with the reason `Argument list too long` (see
"Errors"). Put a long list into a file, and queue a command or a script that reads it.

## Errors

- A usage error, such as a missing `--` or an unknown option: the reason on stderr, exit 125.
  This holds for every command. `--help` and `--version` exit 0, and the `--help` of a command says what each of its arguments is.
  - It has at most 500 bytes, whatever the arguments are. An argument that it repeats is cut to 60 characters, as
    commands are in `status`, and a newline or another control character in it is shown as a space. (`qrun` alone
    prints its help, which is a little longer and always the same.)
  - The usage line shows where the `--` belongs. No tip says to put an unknown option after the `--`: what stands
    there is the command or the id, so the job would be a wrong one. A tip that names a similar option stays.
- Input that the job would not get ("Standard input"): one line, exit 125, and nothing is queued.
- An empty group name (`-g ''`): `qrun: -g needs the name of a group`, exit 125, and nothing is queued.
- The daemon cannot be started or reached: one line, exit 125 (see [daemon](daemon.md)). If it had been given the job already,
  the line says that the job may have run (there, "When the queue cannot be saved").
- An error ends the wait after `run` has noted its task, for example because the daemon is frozen or was lost and cannot be started:
  the same line and exit code as without a task, and at the end of the line what is known of the job. The first
  is for a job that was not seen to end, the second for one that was:

  ```
  qrun: the daemon is not available: no answer in 10s from process 4711: no answer within 5s, log PATH; task 12 may still run or have ended, so do not run its command again: qrun wait 12 prints its result
  qrun: the daemon is not available: ..., log PATH; task 12 has ended, so do not run its command again: qrun wait 12 prints its result
  ```

  - If the line already says that `qrun wait ID` gives the result, as with a full disk ([daemon](daemon.md), "When the queue cannot
    be saved"), it ends after `again`.
  - A task that is gone gets only the line for that ([wait](submit-wait.md)): there is no result to wait for.
  - As process 1 of a container `run` leaves this out: the job usually ends with it ("When it is stopped").
- On Linux, a directory that is another one where the daemon runs, as in two containers that share a queue: one line, exit 125, and nothing is queued
  ([daemon](daemon.md#containers-and-sandboxes-that-share-a-queue)).
- Bad directory (missing, not a directory, one that may not be entered, or one whose path is not UTF-8, which the daemon cannot take) or bad config: one line,
  exit 125, and nothing is queued. The directory is cut to 1,024 characters, the longest path of macOS, and not to
  60: the end of a path is what tells two worktrees apart.
- An error answer from the daemon: one line, exit 125. If the daemon cannot save its queue, nothing is
  queued ([daemon](daemon.md), "When the queue cannot be saved").
- The job cannot be recorded ([daemon](daemon.md), "After a crash") when its turn comes: as in the next point,
  with the reason `did not run, because it cannot be recorded in PATH (ERROR)`, and what to do. `ERROR` is what
  the shell said, for example `sh: line 5: PATH: No space left on device`. Its words differ from system to system:
  dash says `printf: I/O error` when the disk is full.
- The job cannot be started when its turn comes, for example because its directory was deleted: exit 125,
  and a line with the reason takes the place of the header and the output. There is no log.

  ```
  qrun: task 12 cannot start in /Users/me/project: No such file or directory
  qrun: task 12 not started (exit 125), waited 3m12s, ran 0s, no log
  ```

  If the directory is there, it is the shell that was not found, as in an image without one:
  `qrun: task 12 cannot start /bin/sh in /: No such file or directory; install a shell there, qrun starts every job with it`.
  If there is a `/bin/sh` too, the line is the one above: the directory can be back by then, or the daemon does not see it.

  ([Decision](../decisions/2026-12-24-report-of-a-job-that-never-started.md).)
- The saved log cannot be read: one line on stderr with the reason, in place of the header and the
  output. If reading fails after some lines were printed, the reason comes after them. Either way the
  result line and the exit code are those of the job.
- The log or the result cannot be saved, for example because the disk is full: one line on stderr says so and where the output is. The
  report and the exit code are those of the job ([daemon](daemon.md), "When the queue cannot be saved").
- If `run` itself is stopped or killed (for example by a harness timeout), the task stays queued
  or running, and `run` says so if it can ("When it is stopped"). Running the same command again re-attaches; `qrun cancel ID` removes
  it. If the job has ended by then, see "A result nobody has read".

## After the job

The job is over when its first process ends. What it leaves running in its process group is ended with it, and so
is what that has started ([daemon](daemon.md), "What a job leaves running").

The finished task is removed from the daemon once its result is read. The full log and a
JSON result file are kept (see [log](log.md)).

## Works when

The tests are in `tests/integration.rs`, or in the file named before them.

"Behaviour": `a_job_sees_nothing_of_the_command_that_started_the_daemon`,
`a_job_runs_in_the_directory_that_was_named`, `caller_environment_reaches_the_job`,
`a_variable_that_is_not_utf8_is_left_out`,
`a_job_does_not_notice_that_it_is_recorded`,
`a_job_that_has_ended_holds_nothing` (`QRUN_HOLDERS`),
`a_job_has_the_limits_of_the_daemon_and_not_those_of_the_caller`, `arguments_survive_quoting`,
`a_job_starts_when_the_path_of_the_caller_holds_no_sh`,
`a_job_can_begin_with_a_variable_or_be_a_builtin_of_the_shell`,
`a_variable_in_front_of_the_command_can_have_any_value`,
`an_argument_after_the_command_is_no_variable`,
`a_whole_command_line_in_one_argument_is_no_variable`,
`a_command_that_begins_with_a_dash_is_a_command`,
`the_queued_note_says_how_many_are_ahead`, `run_reports_exit_codes`,
`a_blocked_run_survives_a_stopped_daemon`, `run_and_wait_return_within_a_second_of_the_end`. In
`src/pueue.rs`: `ahead_are_the_unfinished_jobs_of_the_group_that_come_first`. In `src/quote.rs`:
`plain_words_stay_bare`, `spaces_and_specials_are_quoted`, `single_quotes_are_escaped`,
`join_quotes_each_argument`, `only_the_value_of_a_variable_before_the_command_is_quoted`,
`what_is_no_variable_is_quoted_as_a_whole`.

"Output", the header and the lines: `tail_limits_output_and_keeps_full_log`,
`without_a_number_of_lines_the_last_60_are_printed`, `ordinary_output_is_printed_as_it_is`,
`a_long_line_is_cut_and_the_log_keeps_it`, `a_cut_line_shows_the_error_at_its_end`,
`a_cut_line_does_not_colour_what_comes_after_it`, `a_cut_line_does_not_leave_a_colour_on`,
`only_linux_lets_a_job_empty_its_own_log` (NUL bytes),
`of_an_overwritten_line_only_the_last_text_is_printed`,
`a_colour_code_after_a_carriage_return_hides_no_text`, `output_is_saved_byte_for_byte`,
`a_report_has_at_most_25000_characters_by_default`, `a_log_is_never_held_in_memory`. In `src/tail.rs`:
`the_last_lines_are_shown`, `a_long_line_is_cut_at_a_character`, `a_line_can_be_longer_than_a_piece`,
`a_cut_line_has_no_codes_for_the_terminal`,
`a_cut_line_with_codes_takes_back_what_a_line_before_it_has_set`,
`nul_bytes_side_by_side_are_left_out_and_counted`, `only_the_last_text_of_an_overwritten_line_counts`,
`an_overwritten_line_takes_back_what_a_line_before_it_has_set`,
`codes_alone_do_not_overwrite_a_line`, `a_code_that_erases_the_line_overwrites_it`,
`codes_after_a_carriage_return_can_be_split`, `the_codes_that_are_held_are_bounded`,
`what_is_not_utf8_is_replaced_as_the_standard_library_does`,
`a_report_has_a_limit_unless_the_caller_names_a_number_of_lines`.

"Output", the result line: `a_result_says_how_long_the_job_has_waited_and_run`,
`the_result_line_has_a_colour_on_a_terminal`, `a_signal_that_a_shell_has_seen_is_a_failure`,
`cancel_and_waiters_may_collect_a_running_task_together`, `the_queue_goes_on_after_the_daemon_was_stopped`.
In `src/fmt.rs`: `a_duration_has_at_most_three_parts`.

"Dedupe": `submit_then_wait_and_dedupe`, `the_attached_note_says_whether_the_job_has_started`,
`only_the_same_command_in_the_same_directory_and_group_is_attached_to`,
`only_a_job_that_is_saved_is_attached_to`.

"A result nobody has read": `a_result_that_nobody_has_read_is_named`.

"Inside a job": `a_run_in_the_group_of_its_own_job_is_refused`,
`a_run_in_the_group_of_an_outer_job_is_refused`,
`a_run_in_the_group_of_an_outer_job_that_waits_for_nobody_is_told_to_submit`,
`a_refused_run_of_a_command_that_is_already_queued_names_its_task`,
`a_wait_that_would_never_end_is_refused`, `a_job_that_has_ended_holds_nothing`,
`inside_a_job_only_a_wait_for_itself_is_refused`, `a_job_that_clears_its_environment_is_not_refused`.

"Two jobs that wait for each other":
`of_two_jobs_that_wait_for_each_others_group_the_second_is_refused`,
`a_job_and_the_task_it_attached_to_do_not_wait_for_each_other`,
`a_run_that_gets_the_second_place_of_a_group_is_not_refused`, `a_wait_that_was_killed_refuses_nobody`. In
`src/deadlock.rs`: `a_circle_of_jobs_is_found` (also of three), `a_place_that_gets_free_is_no_circle`,
`a_job_outside_the_circle_is_not_refused`, `a_wait_counts_only_while_its_process_holds_it`.

"Options": `a_group_without_a_name_is_never_used`, and the tests of "Behaviour" and "Output".

"Standard input": `a_shell_that_is_fed_more_than_a_pipe_holds_can_queue`, `a_job_that_reads_its_input_ends_at_once`, `a_job_that_reads_its_input_only_from_a_pipe_does_not_read_it`,
`a_job_that_reads_its_input_is_reported_as_it_was_given`, `a_script_on_standard_input_is_refused`, `a_refused_input_is_left_as_it_was`,
`a_shell_that_is_fed_through_a_pipe_can_queue`. In `src/input.rs`: `a_pipe_is_whole_only_once_its_writer_is_gone`,
`a_socket_is_whole_once_nobody_can_write_to_it`, `a_file_counts_from_where_it_is_read`, `what_is_no_file_pipe_or_socket_holds_nothing`.

"A command that is too long": `a_command_that_is_too_long_is_not_started`.

"Errors": `a_usage_error_exits_125`, `help_says_what_each_argument_is`, `a_usage_error_is_short_whatever_the_arguments_are`,
`a_usage_error_does_not_say_to_put_an_option_after_the_dashes`, `a_long_group_or_directory_is_cut`,
`a_group_without_a_name_is_never_used`, `a_directory_that_is_not_utf_8_is_refused_before_anything_is_queued` (Linux),
`a_daemon_that_cannot_be_started_is_one_line`,
`a_refused_job_may_have_run_if_no_daemon_can_be_started`,
`a_bad_directory_is_one_line_and_queues_nothing`, `a_bad_config_stops_only_the_commands_that_queue`,
`an_error_answer_from_the_daemon_is_one_line`, `a_job_does_not_run_when_the_records_were_deleted`,
`a_job_that_never_started_is_not_reported_as_failed`,
`a_log_that_cannot_be_read_is_one_line_and_keeps_the_exit_code`,
`a_log_or_result_that_cannot_be_saved_leaves_the_task_in_the_daemon`,
`a_run_that_is_killed_leaves_its_queued_job_in_the_queue`,
`a_run_that_is_killed_leaves_its_running_job_alone`,
`a_run_that_gives_up_on_a_frozen_daemon_says_that_its_job_may_go_on`,
`a_run_that_gives_up_after_the_end_of_its_job_says_that_it_has_ended`. In `src/cmd.rs`:
`an_error_that_ends_a_wait_says_once_what_is_known_of_the_job`, `a_missing_shell_is_not_a_missing_directory`,
`a_read_error_after_the_first_lines_leaves_the_result_line_and_the_exit_code`.

"When it is stopped": `a_stopped_run_or_wait_says_that_its_job_goes_on`, `a_run_that_is_blocked_is_stopped_at_once` (also a job
that has just ended), `a_line_that_cannot_be_written_keeps_no_stopped_wait`,
`a_run_that_has_no_task_yet_is_stopped_without_a_word`,
`a_run_that_is_stopped_while_it_prints_does_not_say_that_its_job_goes_on`, `a_signal_that_was_ignored_stops_no_run`,
`a_run_that_is_process_1_is_not_stopped` (Linux), `the_daemon_and_the_jobs_of_a_waiting_run_are_stopped_as_usual`,
`a_run_that_is_killed_leaves_its_running_job_alone` (SIGKILL). In `src/stopped.rs`: `a_line_that_blocks_ends_the_process_all_the_same`,
`a_line_that_comes_late_is_written_if_stderr_takes_it`,
`a_program_that_is_started_meanwhile_is_stopped_as_usual`.

"Under Gemini CLI": `under_gemini_cli_a_wait_says_where_its_job_stands`, `without_gemini_cli_a_wait_is_silent`,
`a_sign_of_life_that_cannot_be_written_changes_no_wait`. In `src/cmd.rs`:
`a_sign_of_life_is_due_after_every_four_minutes`, `a_sign_of_life_names_the_state_and_the_place_or_the_time`.

"After the job": `submit_then_wait_and_dedupe`, `a_result_says_how_long_the_job_has_waited_and_run`.
What it leaves running: `what_a_finished_job_leaves_is_ended_with_it`.

Not tested:

- That `ran` is at most 0.3 seconds too long: on a busy machine it can be more. By hand on macOS, `qrun run -- true`
  said `ran 0.3s`.
- The words for a full disk in "Errors", which need one. Shown by hand in
  [this ticket](../../tickets/done/2026-12/2026-12-24-full-disk-empties-last-id.md).
- The number for macOS in "A command that is too long", because the environment counts too. The test takes a command
  that is longer in any case.
- The circles that are not noticed, and the calls that are refused although both jobs would have ended: these are
  limits of what qrun can see, not promises.
- "When it is stopped": a second signal, because it would have to come within microseconds of the first one. By hand on
  macOS with `timeout`, which sends its signal twice: the line came 40 times out of 40.
- "Under Gemini CLI" in Gemini CLI itself. By hand in a pseudo-terminal with `GEMINI_CLI=1`, with a wait of 9 minutes.
