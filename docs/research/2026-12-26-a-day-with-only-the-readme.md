# With only the README an agent gets through, but its wrong calls get long or misleading answers

Date 2026-12-26. Track: use it as an agent. The question: an agent knows only the README, uses every command, and
makes the mistakes such an agent makes. What does it get back that is wrong, misleading or too long, now that most
messages have changed since the [first turn](2026-12-24-use-it-as-an-agent.md)?

## Answer

Results, exit codes and the queue were right in every trial, also in the ones about "Must never happen" in
[goals](../goals.md), with one exception: the size of a usage error. What does not hold is at the edge, where a call is wrong.

| | What happens | Goes to |
|---|---|---|
| 1 | A usage error repeats the wrong argument whole: 20.8 KB for a forgotten `--` | `2026-12-26-usage-errors-long-and-misleading.md` |
| 2 | For an unknown option it gives a tip that, when followed, queues a job that can only fail | same ticket |
| 3 | A command that begins with `-` is read as options of `/bin/sh`: 24 lines of its usage | `2026-12-26-command-that-begins-with-a-dash.md` |
| 4 | An agent whose job somebody else cancelled gets `killed (exit 137)`, which the block for agents does not explain | criterion in `2026-12-24-instructions-true-in-each-harness.md` |
| 5 | The path that `log` gives for a running job is a copy that never grows, and nothing says so when it is printed | known for the README (same ticket); a note of the program is an idea |
| 6 | In `status`, all directories looked the same | known idea, evidence added |
| 7 | A misspelt `[group]` in the config file is ignored without a word | idea |

## How this was found

macOS (Darwin 27.2.0), the installed `qrun` (built from `main`, whose last commit was `eee1971`), a `QRUN_HOME` of its
own, about 120 short jobs (`sleep`, `echo`, small scripts). Every output is from a run; paths are shortened. This was one
agent playing the part, with the feature docs read before some of the trials. It was not a fresh agent watched from
outside. Not tried: Linux, a sandbox, a real harness.

## 1. and 2. Usage errors

The forgotten `--`, with the whole command as one string of 20,698 characters (a script written into the call):

```
$ qrun run "$SCRIPT"          exit 125, 20,810 bytes on stderr
$ qrun wait "$SCRIPT"         exit 125, 20,801 bytes
```

The text is clap's, which repeats the argument with all its lines. Every other message about a command is cut to 60
characters. The harm is small, because the agent has just written that text itself; but it pays for it twice.
`-g` and `-C` with a name of 3,000 characters repeat it too (3,031 and 3,055 bytes).

An agent guesses options that other tools have. `--tail` for `submit`, `--timeout`, `--cwd`, `-t`, `--all`:

```
$ qrun submit --tail 5 -- true
error: unexpected argument '--tail' found

  tip: to pass '--tail' as a value, use '-- --tail'
$ qrun submit -- --tail 5 -- true          # does what the tip says
113
```

Task 113 waits for its turn and then fails with exit 2 and part 3. For `wait --timeout 5 3` the tip leads to a second
usage error. The tip is right for tools that take any text as a value. In qrun, what stands after `--` is a command or an id.

The usage line below it (`Usage: qrun run [OPTIONS] -- <CMD>...`) is right and is what helps.

## 3. A command that begins with a dash

An option on the wrong side of `--` is an easy slip:

```
$ qrun run -- -g gpu true
qrun: queued task 114 in group heavy
qrun: 24 lines
/bin/sh: -g: invalid option
Usage:	/bin/sh [GNU long option] [option] ...
... (21 more lines)
qrun: task 114 failed (exit 2), waited 0.1s, ran 0.3s, log ...
```

The job is started with `exec /bin/sh -c "$1"` (`shell_command` in `src/jobs.rs`). A shell reads a line that begins with
`-` as more options. [run](../features/run.md), "Behaviour", 2, says that arguments arrive as written. With `--` before the
line, `/bin/sh`, `bash`, `dash` and `zsh` of this Mac all answered `-g: command not found` in one line, exit 127, and ran
an ordinary line as before.

## 4. Two agents, one job, one cancel

Agent A runs `./suite.sh`, B runs the same and is attached. A cancels. B gets:

```
qrun: identical command already running for 0.8s, attached to task 24; it does not see later changes
qrun: 2 lines
...
qrun: task 24 killed (exit 137), waited 0.2s, ran 1.8s, log ...
```

As documented ([run](../features/run.md), "Output"). But the block for agents explains only `cancelled (exit 130)`,
"somebody cancelled the task before it ran". To many an agent 137 means that memory ran out, and it would look for a fault
that is not there. The block also says `qrun cancel ID` "removes a task", and not that others may be waiting for it.

## 5. The log of a running job

```
$ P=$(qrun log 44)            # the job prints a line per second
lines in P after 0, 1.5 and 3 s:   2  2  2
after a second qrun log 44:        6
```

`tail -f P` still showed two lines some 4 seconds after the job had ended: at the end the file is replaced by a new one. An agent that
looks at such a file twice sees a job that hangs. For a queued job `log --print` prints nothing at all, exit 0.
That the README has to say it is known since [2026-12-24](2026-12-24-instructions-block-against-the-program.md). An
agent that has only the path in front of it does not read the README again.

## 6. and 7. Smaller

- `status` cuts the directory at its end. Two worktrees (`.../worktrees/fix-the-login-page`, `.../add-dark-mode`) with the
  same command gave two lines that differ in the id only. An agent that looks for its own job cannot find it.
- `[group]` in place of `[groups]`, or `cpu = 2` outside any table: the group runs with limit 1, and nothing is said. The
  result is safe, only slower than what was asked for.
- `wait` and `cancel` take one id. `qrun wait 33 34` is a usage error that names the 34, which is clear enough.
- `cancel` of a job whose result was read says `no task 4`, while `wait 4` and `log 4` know it. As documented.

## What an agent pays

Bytes, with a log path of 95 characters in the result line:

| Call | Printed |
|---|---|
| `submit`, stdout and stderr | 39 |
| `submit` that attaches | 63 |
| `wait`, a job without output | 169 |
| the same `wait` again, from the saved result, for a command of 20,698 characters | 292 |
| `status` with that one job | 209 |
| `status` with 26 jobs, then again | 2,095, then 104 |
| `run`, 80 lines of 5,000 characters | 24,850 |
| `status --json` with the command of 20,698 characters | 20,869 (documented: nothing is cut) |

## What held

- "Must never happen", exit codes: 0, 1, 2, 3, 125, 127, 130, 137 and 143 (a `run` ended with TERM) were as documented.
- 30 rounds of `submit` and `cancel` with 0, 0.2 or 0.35 s between: 10 `cancelled`, none of which had run; 17 `killed`; 3 `had
  already ended, ok (exit 0)`, all of which had run. `cancel` and `wait` agreed each time.
- Four callers at once, two with the same command: three jobs one after the other, each caller with its own exit code.
- The daemon ended with SIGKILL while one job ran and one waited: the first `killed (exit 137)`, the rest of its script never
  ran, the second ran once, and both waiting `run`s gave the right result.
- A `run` ended by a time limit: the same command attached to the running job; after its end the note named the unread result.
- What a job left in the background with `&` was gone when `run` returned.
- A job in a directory that was deleted: `not started`, exit 125, with the reason.
- `run` and `wait` inside a job were refused in words that say what to do; `-g other` worked.
- The errors for a bad directory, a bad limit and broken TOML: one line each, nothing queued.
