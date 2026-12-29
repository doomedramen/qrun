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
  output line. After stopping another agent, look at `qrun status --json` once and cancel its jobs.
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
- One script for steps that belong together, without `qrun` in it, and in a file: a job gets no input (`<<E`, a pipe).
- Call it plainly, `qrun run -C DIR -- CMD`: `cd` or a redirection keeps it in your sandbox. If that blocks it, ask
  your user (never set it yourself: it lets out everything) for: Claude Code
  `sandbox.excludedCommands: ["qrun *"]`; Codex `prefix_rule(pattern = ["qrun"], decision = "allow")` in
  `~/.codex/rules/default.rules`; Antigravity CLI `command(qrun)` under `permissions.allow` in
  `~/.gemini/antigravity-cli/settings.json`; Grok Build (once Cursor) `qrun` in its allowlist.
