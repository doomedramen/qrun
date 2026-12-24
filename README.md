# qrun

A small CLI that lets AI coding agents (and people) queue heavy jobs on one machine
with very little token use. It is a thin layer over [pueue](https://github.com/Nukesor/pueue):
pueue does the queueing and the daemon, qrun adds terse output, queue-wait vs run-time
accounting, dedupe, and log files.

What it does for an agent:

- Heavy jobs (test suites, benches, GPU runs) run one at a time (or as many as the group allows).
- The agent sees the last N lines of output, not thousands, and one result line.
- Time spent waiting in the queue is reported separately from the job's run time.
- An identical command already queued or running is attached to, not queued twice.

## Install

Needs pueue with its daemon running:

```sh
brew install pueue
brew services start pueue
cargo install --path .
```

If the daemon is down, qrun prints one line with the fix and exits with code 2.

## Commands

```sh
qrun run [-g GROUP] [--tail N] [-C DIR] -- CMD...   # queue, wait, print tail, exit with the job's code
qrun submit [-g GROUP] [-C DIR] -- CMD...           # queue, print only the task id
qrun wait ID [--tail N]                             # block until done; same output and exit code as run
qrun status [--json]                                # queued/running: id, group, state, waited, ran, dir, command
qrun log ID [--print]                               # path of the full log (or print it)
qrun cancel ID                                      # cancel a queued or running task
```

`run` and `wait` print one header line, the last N lines (default 60) of output, then:

```
qrun: task 12 ok (exit 0), waited 3m12s, ran 4m05s, log /Users/me/.cache/qrun/logs/20261218-211500-12.log
```

The exit code is the job's own. Errors of qrun itself exit with 125; a missing daemon exits with 2.

Behaviour notes:

- The job runs in the caller's directory (or `-C DIR`) with the caller's environment
  (`CARGO_TARGET_DIR` and friends are passed through).
- Arguments are shell-quoted, so `qrun run -- sh -c 'echo "a b"'` arrives as written.
- Dedupe: same command, directory and group while queued or running means attach to that task
  (a note goes to stderr).
- Finished tasks are removed from pueue once their result is read. Full logs stay in
  `~/.cache/qrun/logs/` (named `YYYYMMDD-HHMMSS-ID.log`, plus a `.json` with the result)
  and are pruned after 7 days. `wait` on an already collected task answers from the saved result.
- If `run` is killed (for example by an agent harness timeout) the task stays queued; run the same
  command again to re-attach, or `qrun cancel ID`.
- Output has no colour unless stdout is a terminal (and `NO_COLOR` is unset).
- `QRUN_GROUP` sets the default group; `QRUN_CONFIG`, `QRUN_HOME` and `QRUN_PUEUE` override
  the config file, the cache directory and the pueue binary.

## Groups

Limits live in `~/.config/qrun/config.toml`:

```toml
[groups]
gpu = 1
cpu = 2
```

A group missing in pueue is created with its limit on first use. Groups not in the file get a
limit of 1. The default group is `heavy` (limit 1).

## For agents

Paste this into a project's CLAUDE.md / AGENTS.md:

```markdown
## Heavy jobs: use qrun

This machine is shared by several agents. Run anything heavy (test suites, benches, the game, GPU work)
through `qrun` so jobs run one at a time and the output stays small.

- Compile outside the queue (for example `cargo test --no-run`), then run the heavy part queued:
  `qrun run -- cargo test --release --test sim`
- `qrun run [-g GROUP] [--tail N] -- CMD...` waits in line, runs, prints the last 60 lines and a final
  line `qrun: task 12 ok (exit 0), waited 3m12s, ran 4m05s, log PATH`. Its exit code is the job's.
  Waiting time is queue time, not slowness of the job. Read the full log from PATH only if you need it.
- For long jobs, do not block: `qrun submit -- CMD...` prints a task id; then start
  `qrun wait ID` as a background command and carry on. You are notified when it finishes.
  Do not poll with sleep loops.
- Running the same command twice attaches to the first instead of queueing a copy.
- `qrun status` shows the queue, `qrun cancel ID` removes a task.
- If it says the pueue daemon is not running: `brew services start pueue`.
```
