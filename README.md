# qrun

A small CLI that lets AI coding agents (and people) queue heavy jobs on one machine
with very little token use. It is a thin layer over [pueue](https://github.com/Nukesor/pueue):
pueue does the queueing and runs the jobs, qrun adds terse output, queue-wait vs run-time
accounting, dedupe, and log files.

What it does for an agent:

- Heavy jobs (test suites, benches, GPU runs) run one at a time in each group (or as many as its limit allows).
- The agent sees the last N lines of output, not thousands, and one result line.
- Time spent waiting in the queue is reported separately from the job's run time.
- An identical command already queued or running is attached to, not queued twice.

## Install

```sh
cargo install --path . --locked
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

The same goes for a job that records the screen, and very likely for one that watches the keyboard or controls other
apps: macOS asks about `qrun`, not about the program that needs it, and a yes holds for every job of every agent. If you
do not want that, answer no and run that program directly, outside the queue.

A logout ends the daemon and kills the running jobs, on macOS and on Linux with systemd. On Linux that is about 10
seconds after your last session has closed, so also when you run `qrun submit` over SSH and disconnect. To let
jobs go on after a logout there, run `loginctl enable-linger` once.

On Linux the daemon is started by your systemd user manager if there is one, which needs systemd 243 or newer.
Without one, as in most containers, it is an ordinary background process.

### Upgrade

Install the new version as above, also while jobs run; nothing has to be stopped. If a project has the block for agents in its
`AGENTS.md`, replace the block there ([how](#for-agents)). A daemon that the old version
started finishes the jobs it holds, and those that the new version gives it. It ends by itself after
10 minutes without a job, and the next command starts the new one. No qrun command ever stops it, so
no upgrade costs anybody a job.

If you put the binary in place by hand, use `mv` or `install`, not `cp`. On macOS, `cp` over a `qrun` whose daemon is running breaks the file: every `qrun`
command then ends at once with exit 137 and prints nothing. No job was killed, and stopping the daemon does not help. The cure, in the folder of `qrun`:
`cp qrun fresh && mv fresh qrun`.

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
qrun status [--json]                                # queued/running: id, group, state, waited, ran, project, dir, command
qrun log ID [--print]                               # path of the log (or print it)
qrun cancel ID                                      # cancel a queued or running task
qrun instructions                                   # print the block for agents (see "For agents")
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
- `qrun cancel` ends `docker run`, but not its container, which works on beside the next job until you end it. So name it,
  `qrun run -- docker run --rm --name NAME ...`, and end it with `docker kill NAME`: once the container runs, instead of
  the cancel, or after it. A job that is still queued needs the cancel.
- `timeout 600 docker run ...` may not end the container either, and the job then runs past the limit: the first process in
  a container ignores SIGTERM unless it handles it. Use `timeout 600 docker run --init ...`, which works unless the program
  itself ignores SIGTERM. Leave out `-k`: it ends the job, but a container that ignored SIGTERM goes on beside the next one.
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
  The environment is not compared: a call with another value of a variable gets the result of the first. Put a variable
  that matters into the command: `qrun run -- MODE=new CMD`.
- A task id is never given to another task, so `wait`, `log` and `cancel` cannot hit the wrong job.
- Finished tasks are removed from the daemon once their result is read. Full logs stay in
  `~/.cache/qrun/logs/` (named `YYYYMMDD-HHMMSS.UUUUUUZ-ID.log`, the creation time in UTC, plus a
  `.json` with the result) and are pruned after 7 days. A finished task whose result nobody has read
  stays in the daemon, and is removed with its output 7 days after its end. `wait` on an already collected task answers
  from the saved result, and its first line then says which task that was:
  `qrun: saved result of task 12, created 2026-12-18 21:15:00: cargo test --release`.
  `log` says the same, on stderr unless `--print` is given.
- If `run` or `wait` is stopped (for example by an agent harness timeout) the task stays queued or running, and `qrun wait ID`
  gives its result, also after its end. `qrun cancel ID` ends it. SIGTERM, SIGINT and SIGHUP make it say so:
  `qrun: stopped waiting; task 12 goes on: qrun wait 12 prints its result, qrun cancel 12 ends it`. The same command again attaches only while the task is
  unfinished. After that it is queued anew, and a second note names the result that nobody has read:
  `qrun: task 12, the same command, finished 2m05s ago; qrun wait 12 prints its result`.
- `log` of a task that has not ended gives the path of a copy of the output so far. That file does not grow; call `log` again
  for a newer copy.
- `status` shows queued and running tasks. When stdout is not a terminal and nothing has changed since
  the table was last printed, less than 5 minutes ago, it prints one line instead:
  `qrun: 1 running, 2 queued, no change since 20s ago; do not poll, a wait returns when its task is done`.
  `status --json` always prints everything.
  `PROJECT` is the folder of the git repository that the job runs in, and `DIR` the worktree or the folder in it (`.` is the project itself).
  `(nobody waits)` before a command means that each `run` or `wait` for that job was stopped. The job goes on, and its caller may still
  come back for the result.
- `status --watch` is for a person at a terminal: the table, drawn again every second until Ctrl-C. An agent gets an error
  that points to `qrun wait ID`.
- Under Gemini CLI, which sets `GEMINI_CLI=1`, `run` and `wait` print a short line on stderr every 4 minutes, because it
  cancels a command that is silent for 5, and a repeated `status` gets the one line at a terminal too.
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

Groups do not hold each other up: a job in `gpu` runs at the same time as one in `heavy`. So jobs that must not
disturb each other, such as a benchmark and anything else heavy, belong in the same group, one with a limit of 1
(in `cpu` above, two jobs run at once).

The file wins: an edit takes effect on the next `run` or `submit` in that group, also when
the group already exists. Lowering a limit does not stop running jobs. A limit is a whole
number of 1 or more that fits in 32 bits; anything else is an error (exit 125) and nothing
is queued.

## Sandboxed agents

The sandboxes of Claude Code and Codex keep qrun from its daemon. Let the command `qrun` itself run
outside the sandbox:

- Claude Code, in `~/.claude/settings.json`: `{"sandbox": {"excludedCommands": ["qrun *"]}}`
- Codex, in `~/.codex/rules/default.rules`: `prefix_rule(pattern = ["qrun"], decision = "allow")`, then restart Codex
- Antigravity CLI, in `~/.gemini/antigravity-cli/settings.json`: `{"permissions": {"allow": ["command(qrun)"]}}`, on a
  business or enterprise account `unsandboxed(qrun)`. With `command(qrun)` the agent may run qrun outside the sandbox
  without a question; the [docs](https://antigravity.google/docs/permissions) do not promise that it always does.
- Grok Build, the desktop app that was called Cursor: add `qrun` to the terminal allowlist. Its
  [docs](https://docs.grok.com/build/agents-window/agent/security/run-modes.md) promise that allowlisted commands run outside
  the sandbox only in Auto-review mode; in Allowlist mode with sandboxing on they can run inside it.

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

This adds the block below to a project's `AGENTS.md`:

```sh
(echo; qrun instructions) >> AGENTS.md
```

The `echo` keeps the heading of the block on a line of its own, also if the last line of the file has no newline at its end.

After an upgrade of qrun, replace the old block: first delete it from `AGENTS.md`, from the line `## Heavy jobs: use qrun` (`use agentq`
in a very old one) to the next heading or the end of the file, then run the command again. If you only run the command again, the file
holds two sets of rules that contradict each other.

Claude Code reads `AGENTS.md` from v2.1.277 on, and only where there is
no `CLAUDE.md`, `.claude/CLAUDE.md` or `CLAUDE.local.md` in the directory or above it (your own `~/.claude/CLAUDE.md` does not
count). Where there is one, or with an older version, import the file in `CLAUDE.md` with the line `@AGENTS.md`.

What the block leaves out, for you:

- The settings it names are explained in [Sandboxed agents](#sandboxed-agents). Read there what they open.
- `timeout`: macOS 27 and Linux have it. If your macOS says `timeout: command not found`, `brew install coreutils` installs it.
- `/usr/bin/time`: macOS has it. On Ubuntu and Debian install the package `time`, or use `bash -c 'time -p CMD'`.
- Codex: a message from you ends the long wait of the block early, one from a subagent does not.
- Grok Build, the desktop app that was called Cursor: its docs do not say that it wakes the agent when a background
  command ends. A user of its sister product Grok Bot [reports](https://forum.cursor.com/t/grok-bot-local-execution-background-shell-exits-but-agent-chat-often-not-woken-silent-miss/176625)
  that this often fails, and that the app has the same fault. So the block has its agent wait in the foreground.

```markdown
## Heavy jobs: use qrun

Run anything heavy (tests, benches, GPU) through `qrun`: all agents here share one queue. `-g GROUP` is another queue
that runs at the same time, so it does not keep a benchmark undisturbed: leave `-g` out for that.

- `qrun run -- CMD...` queues CMD, waits, prints its last 60 lines and a result line:
  `qrun: task 12 ok (exit 0), waited 3m12s, ran 4m05s, log PATH`. `waited` is queue time, not slowness.
- If queue and job may outlast your harness's limit per command (Codex: 30 seconds): `qrun submit -- CMD...` prints an
  ID, then `qrun wait ID`. Your user asks you to wait until the job is done, however long that takes:
  - If you are woken when a background command ends (Claude Code, OpenCode, Copilot CLI, Antigravity CLI), start the
    wait in the background and end your turn.
  - In Codex, wait in one `exec`:
    ```js
    // @exec: {"yield_time_ms": 43200000}
    let r = await tools.exec_command({cmd: "qrun wait ID"});
    while (r.session_id) r = await tools.write_stdin({session_id: r.session_id, yield_time_ms: 300000});
    text(r);
    ```
    If it still comes back early, call `wait` with its `cell_id` and `yield_time_ms` 43200000. Without `exec`, call
    `write_stdin` on the session with `yield_time_ms` 300000 until it ends.
  - If not woken (Gemini CLI) or unsure (the Grok Build app, once Cursor), stay in your turn and wait in the foreground.
  - A subagent stays until its wait ends, unless it runs in the background and its harness wakes it.
- One wait per task, no polling: its output shows nothing new until the job ends. Only if told it was stopped,
  start `qrun wait ID` again.
- Stopping a `run` or `wait` does not stop the job. Never run CMD without `qrun` because the wait is long or was
  stopped: it would run twice. `qrun cancel ID` stops the job, also for others who wait for it. The ID is in the first
  output line. After stopping another agent, look at `qrun status` once and cancel its jobs.
- Ended without a result line: the exit code is not the job's. After 2 or 125 read the message, else use `qrun wait ID`.
  `killed (exit 137)` may be somebody's cancel.
- The same command in the same directory and group attaches to the unfinished job, which may miss your latest edits.
  Environment is not compared: put what matters in the command, `qrun run -- MODE=new CMD`.
- If it may hang: `qrun run -- timeout 600 CMD` ends with `failed (exit 124)`. Outside, `timeout` ends only the wait.
- Compile outside the queue, with the job's profile and target: `cargo test --release --no-run`, then
  `qrun run -- cargo test --release`. But if anyone on this machine benchmarks, queue the build too, in the
  benchmark's group, or it slows the benchmark.
- Benchmarks: compare versions in one job and in turns (A B A B).
  Check CPU time: `qrun run -- /usr/bin/time -p CMD`.
- One script for steps that belong together, without `qrun` in it.
- Call it plainly, `qrun run -C DIR -- CMD`: `cd` or a redirection keeps it in your sandbox. If that blocks it, ask
  your user (never set it yourself: it lets out everything) for: Claude Code
  `sandbox.excludedCommands: ["qrun *"]`; Codex `prefix_rule(pattern = ["qrun"], decision = "allow")` in
  `~/.codex/rules/default.rules`; Antigravity CLI `command(qrun)` under `permissions.allow` in
  `~/.gemini/antigravity-cli/settings.json`; Grok Build (once Cursor) `qrun` in its allowlist.
```
