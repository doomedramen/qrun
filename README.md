# qrun

qrun is a queue for heavy commands on one machine, made for AI coding agents. However many agents ask, it runs one
benchmark or test suite at a time.

Without it, agents get in each other's way. None of them knows that another has just started a benchmark too. The two
slow each other down, and both agents report wrong numbers. The same benchmark, started twice on a Mac with 10 cores:

| | First run | Second run |
|---|---|---|
| alone | 3.0 s | |
| both at the same moment | 5.8 s | 5.9 s |
| both at the same moment, through qrun | 3.1 s | 3.0 s |

(One run of [this script](https://github.com/doomedramen/qrun/blob/main/scripts/overlap-demo.sh). To try it, in a checkout:
`scripts/overlap-demo.sh "$(command -v qrun)"`.)

An agent puts `qrun run --` in front of the command. Here two agents, in two projects, do that at the same moment.
The first one gets back:

```
$ qrun run -- ./bench.sh
qrun: queued task 11 in group heavy
qrun: 1 line
real 3.26
qrun: task 11 ok (exit 0), waited 0.3s, ran 3.3s, log /Users/me/.cache/qrun/logs/20261228-174924.484432Z-11.log
```

The second one waits for its turn, and its result is just as good:

```
$ qrun run -- ./bench.sh
qrun: queued task 12 in group heavy, 1 ahead
qrun: 1 line
real 3.24
qrun: task 12 ok (exit 0), waited 3.5s, ran 3.3s, log /Users/me/.cache/qrun/logs/20261228-174924.596066Z-12.log
```

- **One queue for all your projects.** It belongs to you as a user of the machine, not to a project or an agent.
- **Little to read.** An agent gets the last 60 lines and one line with the result, not thousands of lines. The full
  output is in the log.
- **The exit code is the job's own**, so scripts work as before.
- **Waiting is not slowness.** `waited` is the time in the queue, `ran` roughly the time of the job.
- **The same command twice runs once.** If it is still queued or running in the same folder, the second caller gets the
  result of the first.

It is for you if several agents, or you and an agent, run tests, benchmarks or GPU jobs on the same Mac or Linux machine.

## Install

```sh
curl -LsSf https://github.com/doomedramen/qrun/releases/latest/download/install.sh | sh
```

This puts one program, `qrun`, into `~/.local/bin`. Or build it yourself, with Rust 1.89 or newer:

```sh
cargo install --locked qrun
```

Then check that it is there:

```sh
qrun --version
```

It prints `qrun` and the version. Do not skip this in a script or a Dockerfile: if the download fails, `curl ... | sh`
prints an error but still ends with exit 0. If the shell does not find `qrun`:

- An error from `curl`, or a line `qrun was not installed: ...`, says what went wrong. Run the install command again.
- Otherwise its folder is not on your `PATH`. The last lines of the installer have a line and the files to put it into, often two. Do that once, in
  each of them (make a file that is not there), so that your agents find `qrun` too, and restart them and your terminals. For the shell you are in, run the line itself:
  `export PATH="$HOME/.local/bin:$PATH"` (`$HOME/.cargo/bin` after `cargo install`).

There is nothing to configure and no service to start. The first command starts a small background process, which ends
by itself when it has had nothing to do for a while.

`qrun` is also the name of a command of [Qlib](https://github.com/microsoft/qlib). In a Python environment that has Qlib,
you get that one while the environment is active.

## Run a first job

```
$ qrun run -- echo hello
qrun: queued task 13 in group heavy
qrun: 1 line
hello
qrun: task 13 ok (exit 0), waited 0.2s, ran 0.3s, log /Users/me/.cache/qrun/logs/20261228-174931.520439Z-13.log
```

`heavy` is the name of the queue that every job goes into if you do not say otherwise. What you will use most:

```sh
qrun run -- CMD...      # queue CMD, wait, print the end of its output, exit with its exit code
qrun submit -- CMD...   # queue CMD and go on; prints its number, the ID
qrun wait ID            # wait for that job, then print and exit as run does
qrun status             # what is queued and running
qrun cancel ID          # end a job, queued or running
```

**Is there a `&&`, `;` or `|` in the command?** Your shell splits the line there, before qrun sees it. `qrun run -- cd web && ./bench.sh` queues only
`cd web`, and the benchmark then runs outside the queue, beside the jobs of others. Write one of these:

```sh
qrun run -C web -- ./bench.sh               # in another folder
qrun run -- sh -c 'cd web && ./bench.sh'    # several steps as one job
```

`qrun status --watch` shows the queue live, for a person at a terminal. All commands, options and settings, and how to run more than one job at
a time, are in [Using qrun](https://github.com/doomedramen/qrun/blob/main/docs/using.md).

## Give it to your agents

An agent uses qrun when its instructions say so. In your project's folder, this adds them to the end of `AGENTS.md`:

```sh
(echo; qrun instructions) >> AGENTS.md
```

That text, the block, is at the end of this page. Agents that are already running have to be restarted to see it.

| Harness | Reads `AGENTS.md` | Wakes the agent when a wait ends | Sandbox |
|---|---|---|---|
| Claude Code | yes, if there is no `CLAUDE.md` | yes | setting 1 |
| Codex | yes | no | setting 2 |
| Antigravity CLI | yes | yes | setting 3 |
| Grok Build, the app (Cursor until 2026-11-30) | yes | not known | setting 4 |
| Grok Build in the terminal, `grok` | yes | not known | off by default |
| Gemini CLI | only with a setting | no | off by default |
| OpenCode | yes | yes | has none |
| Copilot CLI | yes | yes | off by default |

- **Claude Code**: if the project has a `CLAUDE.md`, add the line `@AGENTS.md` to it.
- **Gemini CLI** reads only `GEMINI.md`. To make it read both, put this into `~/.gemini/settings.json`:
  `{"context": {"fileName": ["AGENTS.md", "GEMINI.md"]}}`
- **A very long `AGENTS.md`**: move the block near the top. Codex reads 32 KiB of all such files together, and Antigravity CLI
  24,000 bytes of each file. What is cut is the end, where the command above puts the block.
- **Not woken**, or not known: the block tells those agents to wait in the foreground.

### Settings for sandboxes

A sandbox keeps `qrun` from its queue. A blocked command usually queues nothing and says `qrun: a sandbox blocks qrun`. If your agents run
in one, let the command `qrun` out:

1. Claude Code, if you turned its sandbox on, in `~/.claude/settings.json`: `{"sandbox": {"excludedCommands": ["qrun *"]}}`
2. Codex, in `~/.codex/rules/default.rules`: `prefix_rule(pattern = ["qrun"], decision = "allow")`. Then restart Codex.
3. Antigravity CLI, in `~/.gemini/antigravity-cli/settings.json`: `{"permissions": {"allow": ["command(qrun)"]}}`, with a business or enterprise
   account `unsandboxed(qrun)`.
4. Grok Build, the app: add `qrun` to the terminal allowlist (Settings > Agents > Approvals & Execution).

If the file already has settings, add this to them. **Know what it opens**: jobs run outside the sandbox, so an agent can then run any command with your full
access, as `qrun run -- ANYTHING`. More on this, and on each harness, is in
[Agents and sandboxes](https://github.com/doomedramen/qrun/blob/main/docs/agents.md).

## Wait, do not poll

Agents like to look every few seconds whether a job is done. With qrun that is never needed:

- **There is nothing to see.** `qrun run` and `qrun wait` print no output of the job until it ends, and return within a second of
  its end.
- **Every look costs.** For each one the model has to answer again, with the whole conversation as its input. A wait of
  an hour is one command. While it waits, the model does nothing, so waiting costs nothing.
- **Nothing is lost if the wait is cut off**, for example by a time limit of the harness. The job goes on, and `qrun wait ID` waits for it again.

So an agent makes one call and stays with it, or ends its turn if its harness wakes it. The block for agents says how to do that in each harness.

## Benchmarks you can trust

- qrun keeps the queued jobs of one group apart, not what runs in another group or beside the queue. A build of another agent [made a benchmark take 1.3 to 2.2 times as long](https://github.com/doomedramen/qrun/blob/main/docs/research/2026-12-27-a-build-beside-the-benchmark.md).
  In a project that benchmarks, tell all agents to queue their builds too.
- Compare two versions in one job, in turns:
  `qrun run -- bash -ec 'for i in {1..10}; do time -p ./old; time -p ./new; done >/dev/null'`.
  It prints a time for each run, `./old` first, and the job fails as soon as a version fails.
  To see which one and why, run each alone: `>/dev/null` also hides errors printed to stdout.
  `hyperfine A B` finishes A before it starts B, and Criterion compares with an earlier run: the machine can change in between.
- Do not compare by `ran`: it is [too coarse for short jobs](https://github.com/doomedramen/qrun/blob/main/docs/using.md#what-run-and-wait-print).
- On a Mac, turn Low Power Mode off. Battery alone did no harm in [the one test we found](https://eclecticlight.co/2021/12/08/do-m1-pro-and-max-cpus-run-slower-on-battery/).

## Systems, upgrading, removing

qrun is tested on macOS (Apple silicon and Intel) and Linux (x86-64 and ARM). Windows is not supported.

**Upgrade** with the install command, also while jobs run: they go on. Then replace the block in your `AGENTS.md`
([how](https://github.com/doomedramen/qrun/blob/main/docs/agents.md#the-block-in-agentsmd)). What your scripts can rely on in later versions is in
[Using qrun](https://github.com/doomedramen/qrun/blob/main/docs/using.md#what-stays-the-same).

**Remove** it once `qrun status` says `qrun: queue empty`. The first line stops the background process:

```sh
kill "$(cat ~/.local/state/qrun/pueue.pid)"
rm ~/.local/bin/qrun    # or: cargo uninstall qrun
rm -r ~/.local/state/qrun ~/.cache/qrun
rm -rf ~/.config/qrun   # your settings, if you made any
```

Then delete the block from your `AGENTS.md` and the sandbox setting. [Installing and running](https://github.com/doomedramen/qrun/blob/main/docs/installing.md)
has the rest: permissions on macOS, what a logout does, and qrun in containers.

## When something else fits better

- Your agents mostly build, and the machine has room for several builds at once: [qex](https://github.com/stephenc/qex) and
  [busybee](https://github.com/githappens/busybee) share out the cores (qex also the memory), so more gets done. In busybee a command that it does not
  know runs alone. In qex two benchmarks can run side by side, unless one of them claims the whole machine.
- Your agents can use a queue only through MCP: [agent-task-queue](https://github.com/block/agent-task-queue). It also runs one job at a time in each queue.
  For a long job the agent asks again, at least every 30 seconds.
- You queue jobs for yourself: [pueue](https://github.com/Nukesor/pueue) can pause jobs, start them at a set time or after one another, and runs on Windows too. qrun
  is built on it. [Task Spooler](https://viric.name/soft/ts/) is a small queue for Unix that can send the output by e-mail.

## Bugs and ideas

Open an [issue](https://github.com/doomedramen/qrun/issues) with the version, the system and the steps, and nothing private from the project you found it in. An
agent asks its human before it posts.

A security hole does not belong in a public issue: [how to report it](https://github.com/doomedramen/qrun/blob/main/SECURITY.md).

## What the agents are told

`qrun instructions` prints this:

```markdown
## Heavy jobs: use qrun

Run anything heavy (tests, benches, GPU) through `qrun`: all agents here share one queue. `-g GROUP` is another queue
that runs at the same time, so never use it for a benchmark.

- `qrun run -- CMD...` queues CMD, waits, prints its last 60 lines and a result line:
  `qrun: task 12 ok (exit 0), waited 3m12s, ran 4m05s, log PATH`. `waited` is queue time, not slowness.
- Not `qrun run -- cd DIR && CMD`: that queues only the `cd`, and what follows `&&`, `;` or `|` runs unqueued. Write
  `qrun run -C DIR -- CMD`, `qrun run -- sh -c 'A && B'`, or put the steps into a script file and queue that (no `qrun`
  inside it, no `<<E`: a job gets no input).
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
    If it comes back early, call `wait` with its `cell_id` and `yield_time_ms` 43200000. Without `exec`, call
    `write_stdin` on the session with `yield_time_ms` 300000 until it ends.
  - If not woken (Gemini CLI) or unsure (the Grok Build app, once Cursor), stay in your turn and wait in the foreground.
  - A subagent stays until its wait ends, unless it runs in the background and its harness wakes it.
- One wait per task, no polling: nothing new shows until the job ends. Only if told it was stopped, start
  `qrun wait ID` again.
- Stopping a `run` or `wait` does not stop the job. Never run CMD without `qrun` because the wait is long or was
  stopped: it would run twice. `qrun cancel ID` stops the job, also for others who wait. The ID is in the first output
  line. After stopping another agent, look at `qrun status --json` once and cancel its jobs.
- Ended without a result line: the exit code is not the job's. After 125 read the message, else use `qrun wait ID`.
  `killed (exit 137)` may be somebody's cancel.
- A job reads its files as it runs, not when queued. The same command, directory and group attach to the unfinished
  job, which may miss your edits. Environment is not compared: put what matters in the command,
  `qrun run -- MODE=new CMD`.
- If it may hang: `qrun run -- timeout 600 CMD` ends with `failed (exit 124)`. Outside, `timeout` ends only the wait.
- Compile outside the queue, with the job's profile and target: `cargo test --release --no-run`, then
  `qrun run -- cargo test --release`. If anyone on this machine benchmarks, queue the build too, in the
  benchmark's group.
- Benchmarks: compare versions in one job, in turns (A B A B). Check CPU time: `qrun run -- /usr/bin/time -p CMD`.
- Call it plainly: `cd` or a redirection keeps it in your sandbox. If that blocks it, ask your user (never set it
  yourself: it lets out everything) for: Claude Code `sandbox.excludedCommands: ["qrun *"]`; Codex
  `prefix_rule(pattern = ["qrun"], decision = "allow")` in `~/.codex/rules/default.rules`; Antigravity CLI
  `command(qrun)` under `permissions.allow` in `~/.gemini/antigravity-cli/settings.json`; Grok Build (once Cursor)
  `qrun` in its allowlist.
```

## Licence

[MIT](https://github.com/doomedramen/qrun/blob/main/LICENSE)
