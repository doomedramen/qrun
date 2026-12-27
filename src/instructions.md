## Heavy jobs: use qrun

Run anything heavy (tests, benches, GPU) through `qrun`: all agents here share one queue. `-g GROUP` is another queue
that runs at the same time, so it does not keep a benchmark undisturbed: leave `-g` out for that.

- `qrun run -- CMD...` queues CMD, waits, prints its last 60 lines and a result line:
  `qrun: task 12 ok (exit 0), waited 3m12s, ran 4m05s, log PATH`. `waited` is queue time, not slowness.
- If queue and job may outlast your harness's limit per command: `qrun submit -- CMD...` prints an ID, then
  `qrun wait ID`.
  - If you are woken when a background command ends (Claude Code, OpenCode, Copilot CLI), start the wait in the
    background and end your turn.
  - If not (Codex, Gemini CLI) or unsure, stay in your turn and wait in the foreground; in Codex look at that one
    session with `yield_time_ms` 300000.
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
- Compile outside the queue, same profile and target: `cargo test --release --no-run`, then
  `qrun run -- cargo test --release`.
- Benchmarks: where results matter, queue builds too, in the same group. Compare versions in one job.
  Check CPU time: `qrun run -- /usr/bin/time -p CMD`.
- One script for steps that belong together, without `qrun` in it.
- Call it plainly, `qrun run -C DIR -- CMD`: `cd` or a redirection keeps it in your sandbox. If that blocks it, ask
  your user (never set it yourself: it lets out everything) for: Claude Code
  `sandbox.excludedCommands: ["qrun *"]`; Codex `prefix_rule(pattern = ["qrun"], decision = "allow")` in
  `~/.codex/rules/default.rules`; Cursor `qrun` in its allowlist.
