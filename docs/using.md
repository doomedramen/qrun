# Using qrun

For people and agents who use qrun: what the [README](../README.md) leaves out. What agents need on top of it is in
[Agents and sandboxes](agents.md), what the daemon needs from the system in [Installing and running](installing.md). The exact behaviour, for whoever
builds qrun, is in the [feature docs](features/).

## Commands

```sh
qrun run [-g GROUP] [--tail N] [-C DIR] -- CMD...   # queue, wait, print the end of the output, exit with the job's code
qrun submit [-g GROUP] [-C DIR] -- CMD...           # queue, print only the task id
qrun wait ID [--tail N]                             # wait until it is done; same output and exit code as run
qrun status [--json]                                # queued and running jobs
qrun status --watch                                 # the same as a live table, for a person at a terminal, until Ctrl-C
qrun log ID [--print]                               # path of the log (or print it)
qrun cancel ID                                      # cancel a queued or running task
qrun instructions                                   # print the block for agents
```

- `-g GROUP`: another queue ([Groups](#groups)).
- `--tail N`: print the last N lines, not the last 60.
- `-C DIR`: run the job in this directory, not in the current one. Do not write `qrun run -- cd DIR && CMD`: that
  [queues only the `cd`](#how-a-job-runs).

## What run and wait print

`run` and `submit` first say on stderr where the job stands: `qrun: queued task 12 in group heavy, 2 ahead`. Without `, 2 ahead` it starts
at once.

`run` and `wait` then print a header line (`qrun: last 60 of 812 lines`), the last lines of the output and a result line:

- At most 500 characters of a line are printed, half from its start and half from its end, and without `--tail` at most 25,000 characters in all.
- Only the result line names the full log.
- qrun's own lines have no colour unless stdout is a terminal (and `NO_COLOR` is unset). Colours that the job prints are kept, except in a line that is cut.

In the result line, `waited` is the time in the queue and `ran` that of the job. `ran` is up to 0.3 s too long, and more on a busy machine. So time
short things inside the job: `qrun run -- bash -c 'time -p CMD'`.

A task that is cancelled while it is still queued gives:

```
qrun: no output
qrun: task 12 cancelled (exit 130), waited 3m12s, ran 0s, no log
```

## Exit codes

| Code | Means |
|---|---|
| the job's own | The job ran. A reader that closes the output early (`\| head`, `\| grep -q`) does not change the code. |
| 130 | The task was cancelled before it ran. |
| 137, `killed` | A cancel or any signal ended the job, also a segfault of its own. On Linux such a segfault can be `failed (exit 139)`. |
| 125 | An error of qrun itself, a wrong call included, or the daemon, the background process that runs the jobs, cannot be started or reached. Or the job could not be started when its turn came, for example because its directory was deleted: then the result line says `not started`. |

A job can end with 125, 130 or 137 too. The result line tells the two apart. A qrun from before 2026-12-30 ends with 2 where the daemon cannot be started or reached.

If the disk is full or `logs/` cannot be written to, `run` and `wait` still give the job's result and its exit code. A line on stderr says that the log is not
saved, where the output is, and how to free its room.

## How a job runs

- **What stands behind `&&`, `||`, `;` or `|` is not in the job.** Your shell splits the line there, before qrun sees it. So `qrun run -- cd web && ./bench.sh`
  queues only `cd web`. qrun says `ok (exit 0)`, and then the shell runs the benchmark outside the queue, beside the jobs of others. The same goes for
  `source .venv/bin/activate && ...`. Put all the steps into the job, in single quotes or in a script:

  ```sh
  qrun run -C web -- ./bench.sh
  qrun run -- sh -c 'cd web && ./bench.sh'
  qrun run -- bash -c 'source .venv/bin/activate && python bench.py'
  ```
- It runs in the caller's directory with the caller's environment (`CARGO_TARGET_DIR` and the like), which is
  [saved on disk](#secrets) until the result is read. A variable that is not UTF-8 is left out.
- The caller's umask and limits (`ulimit`) do not reach it. So with `umask 077`, others may still be able to read the files it makes. Set them in the job:
  `qrun run -- sh -c 'umask 077; CMD'`.
- It gets no input. So `qrun run -- bash -s <<E`, `< file` and `cat file |` are refused with exit 125: put the script into a file and run that. In a
  `while read` loop, a git hook, a hook of your agent (Claude Code gives it JSON), or a script that is itself piped into a shell, add `</dev/null` to the call of qrun:
  `qrun run -- CMD </dev/null`. A script of more than 64 KiB from a pipe is not refused, nor is one whose writer is slow: the
  job runs without it and can end with exit 0. If something waited in the pipe, a line on stderr says that the job does not get it.
- Arguments arrive as written, so `qrun run -- sh -c 'echo "a b"'` works. The whole command can have about 128 KiB on Linux and 1 MB on macOS; a
  longer one is `not started` when its turn comes.
- Python holds back what it prints when that goes to a file, as in a job. So a script that is ended by `timeout` or `qrun cancel` can leave `qrun: no output`, the log
  of a running one stays empty, and in a test suite the prints can come after the report of the failure. `python3 -u` prevents that, and so does a variable where
  Python is started by something else: `qrun run -- PYTHONUNBUFFERED=1 CMD`.
- On macOS, `qrun run -- time -l CMD` ends with `-l: command not found`, because `time` is a word of the shell there. Write `/usr/bin/time -l CMD`.
- If you have exported `SHELLOPTS` with `xtrace` on, lines of qrun's own script (`+ ...`) can appear in the output. `env -u SHELLOPTS qrun run -- CMD` avoids that.
- It is over when its first process ends. What it leaves running in the background, such as a server or a watcher, is killed then, before the
  next job starts, and nothing is printed about it. `&` or `nohup` does not prevent that. To leave something running on purpose, detach it in the job:
  - macOS: `qrun run -- sh -c 'set -m; CMD &'`
  - Linux: `qrun run -- setsid -w sh -c 'CMD &'`
- As root on Linux, run a command as another user with `runuser -u USER -- CMD` or `sudo -u USER CMD`. With `su USER -c CMD` or `runuser USER -c CMD`, CMD
  goes on after a `qrun cancel`, beside the next job. If you are not root, so does whatever `sudo` starts.
- On Linux, `> /dev/stderr` or `> /dev/stdout` in a job empties its log: what it printed before is lost, but the exit code stays right. Write `>&2`
  instead, which is safe. macOS is not affected.

### Docker

- `qrun cancel` ends `docker run`, but not its container, which works on beside the next job until you end it. So name it,
  `qrun run -- docker run --rm --name NAME ...`, and end it with `docker kill NAME`: once the container runs, instead of the cancel, or after it.
  A job that is still queued needs the cancel.
- `timeout 600 docker run ...` may not end the container either, and the job then runs past the limit: the first process in a container ignores
  SIGTERM unless it handles it. Use `timeout 600 docker run --init ...`, which works unless the program itself ignores SIGTERM. Leave out `-k`: it ends
  the job, but a container that ignored SIGTERM goes on beside the next one.

## The same command twice

If a job with the same command, directory and group is queued or running, `run` and `submit` attach to it and queue nothing. A note on stderr says so:

```
qrun: identical command already queued, attached to task 12, 3 ahead
qrun: identical command already running for 3m05s, attached to task 12; may miss edits since it began
```

A job reads each file when it gets to it, not when it is queued. So a job that waits gets every edit made before it starts, also those of others in the
folder, and one that runs can test the old files, the new ones or a mix. Leave the files alone until it has ended, or queue it from a git worktree of your
own. Give a script a name that nobody else uses: if two agents both write `job.sh`, one can get the result of the other's.

To queue a test of your edits while the job with the old files still runs, change the command with a variable: `qrun run -- AFTER=edit CMD` is a job of its own, and
the other one keeps its result, which a `cancel` would take from everybody who waits for it. After the next edit take another value.

The environment is not compared: a call with another value of a variable gets the result of the first. Put a variable that matters into the command:
`qrun run -- MODE=new CMD`.

## When a wait is stopped

If `run` or `wait` is stopped, for example by a time limit of an agent's harness, the job stays queued or running. `qrun wait ID` gives its result, also
after its end, and `qrun cancel ID` ends it. SIGTERM, SIGINT and SIGHUP make the stopped command say so:

```
qrun: stopped waiting; task 12 goes on: qrun wait 12 prints its result, qrun cancel 12 ends it
```

It then ends with 143, 130 or 129.

The same command again attaches only while the job is unfinished. After that it is queued anew, and a second note names the result that nobody has read:
`qrun: task 12, the same command, finished 2m05s ago; qrun wait 12 prints its result`.

## status

It shows queued and running jobs. `PROJECT` is the folder of the git repository that the job runs in, and `DIR` the worktree or the folder in it (`.` is the
project itself). `(nobody waits)` before a command means that each `run` or `wait` for that job was stopped. The job goes on, and its caller may still come back for
the result.

When stdout is not a terminal and nothing has changed since the table was last printed, less than 5 minutes ago, it prints one line instead. `status --json` always prints everything.

```
qrun: 1 running, 2 queued, no change since 20s ago; do not poll, a wait returns when its task is done
```

`status --watch` draws the table again every second. An agent gets an error that points to `qrun wait ID`.

## Logs and results

- Full logs are in `~/.cache/qrun/logs/`, named `YYYYMMDD-HHMMSS.UUUUUUZ-ID.log` after the creation time in UTC, each with a `.json` that has the
  result. They are deleted after 7 days.
- A finished job whose result nobody has read is kept too, and deleted 7 days after its end.
- `wait` for a job whose result was read before answers from the saved result. Its first line then says which job that was:
  `qrun: saved result of task 12, created 2026-12-18 21:15:00: cargo test --release`. `log` says the same, on stderr unless `--print` is given.
- `log` of a job that has not ended gives the path of a copy of the output so far. That file does not grow; call `log` again for a newer copy.
- An ID is never given to another job, so `wait`, `log` and `cancel` cannot hit the wrong one.

### Secrets

A job gets every variable that is exported where you call qrun, tokens included. qrun has to keep them on disk until the job starts, and keeps them until its result is read:

- **Where**: as plain text in `~/.local/state/qrun/state.json`, or in `daemon/state.json` in `QRUN_HOME`.
- **Until when**: until `run` or `wait` has given the result, or the job was cancelled. If nobody reads the result, until the first `run` or `wait` that gives a result more
  than 7 days after the job's end.
- **Who can read it**: you, every program that runs as you, root, and whoever has a backup or a copy of your home folder. Other users cannot, because the folder is closed to them.
- **A copy that stays**: a queue file that qrun cannot read is set aside beside it as `state.json.unreadable-...`, variables included, and never deleted. qrun prints its path when that happens. Delete
  it yourself once you need nothing from that queue.
- **The logs** do not hold the variables, but all that the job printed and its command line. The command line is also in `daemon.log`, beside `state.json`, which is not deleted after 7 days.

So, with a token that must not be on disk:

- Do not export it in the shell in which you start your agents, or leave it out for one job: `env -u TOKEN qrun run -- CMD`.
- If the job needs it, let the job itself fetch it, from a file or a password store: `qrun run -- sh -c 'export TOKEN="$(cat FILE)"; CMD'`. The single quotes matter: in double quotes your
  shell puts the token into the command line.
- Never write it into the command, as in `qrun run -- TOKEN=... CMD`.

## Groups

A group is a queue of its own, with a limit on how many of its jobs run at once. Without `-g`, a job goes into the group `heavy`, whose limit is 1.
Other limits stand in `~/.config/qrun/config.toml`:

```toml
[groups]
gpu = 1
cpu = 2
```

- **Groups do not hold each other up**: a job in `gpu` runs at the same time as one in `heavy`. So jobs that must not disturb each other, such as a
  benchmark and anything else heavy, belong in the same group, one with a limit of 1. In `cpu` above, two jobs run at once.
- A group is made on first use. One that is not in the file has a limit of 1.
- An edit of the file takes effect on the next `run` or `submit` in that group. Lowering a limit does not stop running jobs.
- A limit is a whole number of 1 or more that fits in 32 bits. Anything else is an error (exit 125), and nothing is queued.
- A misspelled name in the file is no error: with `[group]` in place of `[groups]`, or `gpus` for the group `gpu`, the limit stays 1.

## Settings

| Variable | Sets |
|---|---|
| `QRUN_GROUP` | the group for calls without `-g` |
| `QRUN_CONFIG` | another config file |
| `QRUN_HOME` | one directory for everything but the config file: logs and the daemon's files. Each `QRUN_HOME` has a daemon and a queue of its own |

An empty variable counts as not set.

Without `QRUN_HOME` a user has one queue, whatever `HOME` says: `~` in the paths of qrun is the home folder in the user database. `HOME` counts only
for a user without a usable folder there, as in some containers and for many system accounts. Root under a `sudo` that keeps `HOME` has a queue of its
own, and qrun says so. To keep a trial apart, or in a sandbox that can write only to a `HOME` of its own, set `QRUN_HOME`.

`QRUN_HOME` belongs in a folder that only you can write to, such as one in your home folder. In `/tmp` another user can make the folder before you, and whoever owns it
could run commands as you. So qrun refuses a folder that belongs neither to you nor to root: one line, exit 125. The easiest is a path that does not exist yet: qrun
makes the folder, and closes it to others.

## What stays the same

Scripts can rely on this, from 0.2.0 on:

- **The commands and options** under [Commands](#commands), and that `submit` prints only the ID on stdout.
- **The [exit codes](#exit-codes).**
- **The fields of the JSON**, by name and meaning. Times are in seconds:

  | Where | Fields |
  |---|---|
  | `status --json`, a list with an object for each queued or running job | `id`, `group`, `state` (such as `queued` or `running`), `waited_s`, `ran_s` (0 while it is queued), `dir`, `command` |
  | the `.json` beside a [saved log](#logs-and-results) | `id`, `group`, `command`, `dir`, `created_at` (in UTC), `result` (the word in the result line), `exit` (the exit code), `reason` (why a job was `not started`, else null), `waited_s`, `ran_s`, `log` (the path, null if there is none) |
- **The three variables** under [Settings](#settings), and the [config file](#groups).
- **The places**: `~/.config/qrun/config.toml`, `~/.cache/qrun/logs/` with the names of the files in it, and `~/.local/state/qrun/`; in `QRUN_HOME`, `logs/` and `daemon/`. What is inside `~/.local/state/qrun/` and `daemon/` is qrun's own and no part of this.
- **The block for agents**: whatever that of 0.2.0 or of a later version tells an agent to do goes on working.

If one of these has to change, the second number of the version goes up, as from 0.2 to 0.3, and the notes of that release say so first. New commands, options, fields, states and result words can come
with any version.

Everything else can change with any version, above all the text for people and agents: the table of `status`, the result line, notes and errors. So a script takes the exit code and the JSON. A newer Rust
can be needed to build any new version.
