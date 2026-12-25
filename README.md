# qrun

A small CLI that lets AI coding agents (and people) queue heavy jobs on one machine
with very little token use. It is a thin layer over [pueue](https://github.com/Nukesor/pueue):
pueue does the queueing and runs the jobs, qrun adds terse output, queue-wait vs run-time
accounting, dedupe, and log files.

What it does for an agent:

- Heavy jobs (test suites, benches, GPU runs) run one at a time (or as many as the group allows).
- The agent sees the last N lines of output, not thousands, and one result line.
- Time spent waiting in the queue is reported separately from the job's run time.
- An identical command already queued or running is attached to, not queued twice.

## Install

```sh
cargo install --path .
```

That is all: there is nothing else to install and no service to start. pueue's daemon is built into
qrun, and the first command that needs it starts it. It is private to qrun, and a pueue you use
yourself is left alone.

The daemon keeps running in the background and ends by itself once it has had nothing to do for 10
minutes; the next qrun command starts it again. `kill $(cat ~/.local/state/qrun/pueue.pid)` stops it
at once, which kills the running jobs; queued jobs are kept and go on with the next qrun command. If it
cannot be started or does not answer, qrun prints one line with the reason and the path of the daemon's log, and exits
with code 2.

On macOS, a job that reads in Documents, Desktop, Downloads or iCloud Drive, or on a removable or network
volume, needs a permission for `qrun` itself; that of your terminal does not count. If macOS asks about
`qrun`, the job waits for your answer. If a job fails with `Operation not permitted`, allow `qrun` in
System Settings, Privacy & Security, under Files & Folders, or under Full Disk Access if it is not listed
there. Every job of qrun can then read there. macOS may ask again after an upgrade. A project in another
folder needs none of this.

A logout ends the daemon and kills the running jobs, on macOS and on Linux with systemd. On Linux that is about 10
seconds after your last session has closed, so also when you run `qrun submit` over SSH and disconnect. To let
jobs go on after a logout there, run `loginctl enable-linger` once.

On Linux the daemon is started by your systemd user manager if there is one, which needs systemd 243 or newer.
Without one, as in most containers, it is an ordinary background process.

### Upgrade

Install the new version as above, nothing else, also while jobs run. A daemon that the old version
started finishes the jobs it holds, and those that the new version gives it. It ends by itself after
10 minutes without a job, and the next command starts the new one. No qrun command ever stops it, so
no upgrade costs anybody a job.

A daemon from before qrun could do this does not end by itself: it runs, and works with the new
version, until you stop it as above or the machine restarts. Stop it while `qrun status` says
`queue empty`.

### Renamed from agentq

This tool was called `agentq` up to v0.1.0. To switch:

- Install `qrun` as above.
- Move `~/.config/agentq/config.toml` to `~/.config/qrun/config.toml`. The old directories and
  the old `AGENTQ_*` environment variables are not read.
- Switch while the queue is empty: the two binaries do not see each other's saved results.
- Old logs stay in `~/.cache/agentq`.

## Commands

```sh
qrun run [-g GROUP] [--tail N] [-C DIR] -- CMD...   # queue, wait, print tail, exit with the job's code
qrun submit [-g GROUP] [-C DIR] -- CMD...           # queue, print only the task id
qrun wait ID [--tail N]                             # block until done; same output and exit code as run
qrun status [--json]                                # queued/running: id, group, state, waited, ran, dir, command
qrun log ID [--print]                               # path of the full log (or print it)
qrun cancel ID                                      # cancel a queued or running task
```

`run` and `submit` first say on stderr where the job stands. Without `, 2 ahead` it starts at once:

```
qrun: queued task 12 in group heavy, 2 ahead
```

`run` and `wait` print one header line, the last N lines (default 60) of output and a result
line. At most 500 characters of a line are printed, half from its start and half from its end, and
without `--tail` at most 25,000 in all. Only the result line names the full log:

```
qrun: last 60 of 812 lines
...
qrun: task 12 ok (exit 0), waited 3m12s, ran 4m05s, log /Users/me/.cache/qrun/logs/20261218-211500.482913Z-12.log
```

The exit code is the job's own. If the task is cancelled while it is still queued, the exit code is 130 and
the output is:

```
qrun: no output
qrun: task 12 cancelled (exit 130), waited 3m12s, ran 0s, no log
```

If the job cannot be started when its turn comes, for example because its directory was deleted, the exit
code is 125 and the result line says `not started`.

Errors of qrun itself, a wrong call included, exit with 125; a daemon that cannot be started or reached exits with 2.
A reader that closes the output early (`| head`, `| grep -q`) does not change the exit code.

Behaviour notes:

- The job runs in the caller's directory (or `-C DIR`) with the caller's environment
  (`CARGO_TARGET_DIR` and friends are passed through). A variable that is not UTF-8 is left out.
- A job has an empty input: what is piped into `qrun run` does not reach it.
- A job is over when its first process ends. What it leaves running in the background, such as a server or a watcher, is
  killed then, before the next job starts, and nothing is printed about it. `&` or `nohup` does not prevent that. To
  leave something running on purpose, detach it in the job:
  - macOS: `qrun run -- sh -c 'set -m; CMD &'`
  - Linux: `qrun run -- setsid -w sh -c 'CMD &'`
- On Linux, `> /dev/stderr` or `> /dev/stdout` in a job empties its log: what it printed before is lost, but
  the exit code stays right. Write `>&2` instead, which is safe. macOS is not affected.
- Arguments are shell-quoted, so `qrun run -- sh -c 'echo "a b"'` arrives as written. The whole command can have
  about 128 KiB on Linux and 1 MB on macOS; a longer one is `not started` when its turn comes.
- `killed (exit 137)` means a cancel or any signal, also a segfault of the job itself. On Linux such a segfault
  can be `failed (exit 139)` instead.
- Dedupe: same command, directory and group while queued or running means attach to that task.
  A note on stderr says so: `qrun: identical command already queued, attached to task 12, 3 ahead`, or for a
  job that has started
  `qrun: identical command already running for 3m05s, attached to task 12; it does not see later changes`.
- A task id is never given to another task, so `wait`, `log` and `cancel` cannot hit the wrong job.
- Finished tasks are removed from the daemon once their result is read. Full logs stay in
  `~/.cache/qrun/logs/` (named `YYYYMMDD-HHMMSS.UUUUUUZ-ID.log`, the creation time in UTC, plus a
  `.json` with the result) and are pruned after 7 days. A finished task whose result nobody has read
  stays in the daemon, and is removed with its output 7 days after its end. `wait` on an already collected task answers
  from the saved result, and its first line then says which task that was:
  `qrun: saved result of task 12, created 2026-12-18 21:15:00: cargo test --release`.
  `log` says the same, on stderr unless `--print` is given.
- If `run` is killed (for example by an agent harness timeout) the task stays queued or running; run the same
  command again to re-attach, or `qrun cancel ID`. If the job has ended by then, the command is queued anew,
  and a second note names the result that nobody has read:
  `qrun: task 12, the same command, finished 2m05s ago; qrun wait 12 prints its result`.
- `status` shows queued and running tasks. When stdout is not a terminal and nothing has changed since
  the table was last printed, less than 5 minutes ago, it prints one line instead:
  `qrun: 1 running, 2 queued, no change since 20s ago; do not poll, a wait returns when its task is done`.
  `status --json` always prints everything.
- Output has no colour unless stdout is a terminal (and `NO_COLOR` is unset).
- `QRUN_GROUP` sets the default group; `QRUN_CONFIG` names another config file.
  `QRUN_HOME` names one directory for everything but the config file: logs and the
  daemon's files. Each `QRUN_HOME` has a daemon and a queue of its own. An empty variable counts as not set.
- Without `QRUN_HOME` a user has one queue, whatever `HOME` says: `~` in the paths of qrun is the home folder in
  the user database. `HOME` counts only for a user without a usable folder there, as in some containers and for
  many system accounts. Root under a `sudo` that keeps `HOME` has a queue of its own, and qrun says so. To keep
  a trial apart, or in a sandbox that can write only to a `HOME` of its own, set `QRUN_HOME`.

## Groups

Limits live in `~/.config/qrun/config.toml`:

```toml
[groups]
gpu = 1
cpu = 2
```

A missing group is created with its limit on first use. Groups not in the file get a
limit of 1. The default group is `heavy` (limit 1).

The file wins: an edit takes effect on the next `run` or `submit` in that group, also when
the group already exists. Lowering a limit does not stop running jobs. A limit is a whole
number of 1 or more that fits in 32 bits; anything else is an error (exit 125) and nothing
is queued.

## Sandboxed agents

The sandboxes of Claude Code and Codex keep qrun from its daemon. Let the command `qrun` itself run
outside the sandbox:

- Claude Code, in `~/.claude/settings.json`: `{"sandbox": {"excludedCommands": ["qrun *"]}}`
- Codex, in `~/.codex/rules/default.rules`: `prefix_rule(pattern = ["qrun"], decision = "allow")`
- Cursor: add `qrun` to the terminal allowlist.

This opens a lot: `qrun run -- ANYTHING` then runs anything with your full access, because the daemon
and its jobs run outside every sandbox. In Codex, `decision = "prompt"` asks you each time.

Codex with network access on can reach a running daemon with no setting at all, and so can run
commands outside its sandbox. Any daemon that runs commands, such as Docker's, has the same gap.

A command that a sandbox blocks ends at once with exit 2 and `qrun: a sandbox blocks qrun: ...`. Nothing is
queued then.

On Linux, a sandbox that can write to qrun's folder kills a daemon that is started in it, and its jobs. qrun then starts
none, or warns. In Codex it cannot see this if anything stands around the call (`cd DIR; qrun submit`, `2>&1`, a pipe,
`timeout`): `submit` prints an id, and the job is lost. The settings above prevent it.

The settings match only a plain call. Agents should write `qrun run -C DIR -- CMD`, not
`cd DIR && qrun run`, and use no redirections.

## For agents

Paste this into a project's CLAUDE.md / AGENTS.md:

```markdown
## Heavy jobs: use qrun

This machine is shared by several agents. Run anything heavy (test suites, benches, the game, GPU work)
through `qrun` so jobs run one at a time and the output stays small.

- Compile outside the queue (for example `cargo test --no-run`), then run the heavy part queued:
  `qrun run -- cargo test --release --test sim`
- `qrun run [-g GROUP] [--tail N] -- CMD...` waits in line, runs, prints the last 60 lines (long ones cut) and a final
  line `qrun: task 12 ok (exit 0), waited 3m12s, ran 4m05s, log PATH`. Its exit code is the job's.
  `cancelled (exit 130)` means that somebody cancelled the task before it ran; 125 is an error of qrun itself,
  or a job that could not be started (`not started`).
  Waiting time is queue time, not slowness of the job. Read the full log from PATH only if you need it.
- `run` blocks until the job is done, queue time included. Use it only when the wait fits inside your
  harness's limit for one command. For anything longer: `qrun submit -- CMD...` prints a task id; then
  start `qrun wait ID` once, as a background command. You are notified when it finishes.
  `N ahead` in the note of either: N jobs come before yours.
- One wait per task. If a wait is moved to the background or seems to have gone quiet, it is still
  running: do not start another, and do not poll with sleep loops or `qrun status`. Each extra wait
  wakes you again for nothing. With nothing else to do, stop and let the one wait wake you.
- Put steps that belong together in one script and queue it as one job, not one job per step.
- A script or make target that you queue must not call `qrun run` or `qrun wait` itself: the job would wait for
  its own place in the queue. qrun refuses that (`already holds a place in group ...`, exit 125) and says what
  to do instead: run the inner command without qrun, or, for a task that is already queued, `qrun wait ID` once
  the job has ended. Do not run that command a second time.
- Running a command that is already queued or running attaches to that task instead of queueing a copy.
  `does not see later changes`: the result is for the code before your latest edits.
- `qrun status` shows the queue, `qrun cancel ID` removes a task. A `status` that answers
  `qrun: 1 running, 2 queued, no change since 20s ago; do not poll, ...` says how busy the queue is, and
  that nothing changed: do not ask again, let your wait wake you.
```
