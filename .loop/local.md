# Local rules

What this project does differently from the loop's defaults. Read this straight after
`.loop/LOOP.md`. Where it disagrees with that file or with a brief in `.loop/roles/`,
this file wins (rule L15). Anything not listed here follows the loop exactly. A refresh
of the loop never replaces this file, and the human may edit it at any time.

## Rules that differ

- L9 (heavy commands go through the queue): here, the queue is this project's own
  tool. The project dogfoods
  ([decision](../docs/decisions/2026-12-24-dogfood-the-queue.md)): the prefix in
  `.loop/config.toml` is `scripts/q run -g heavy --`, run from the root of your
  worktree. `scripts/q` uses the `qrun` built from `main` when it works, and the
  globally installed tool when it does not. While `agentq` is installed, because other
  projects on the machine still use it, that `qrun` runs inside agentq's queue
  ([how it picks](../docs/architecture.md#dogfooding)).
  Cancel a nested job with the built `qrun cancel ID`, never with `agentq cancel`, which
  would leave the job running outside the queue. `ID` is not the number that agentq
  prints. While the job runs, take it from the built `qrun status`, or from the
  `qrun: queued task ID` line in the file that `agentq log AGENTQ_ID` names.
- Merger brief: here, after each merge the merger also runs
  `cargo build --release` in the main checkout (not a heavy command), so that
  `scripts/q` finds a `qrun` built from the new `main`. A failed build is reported in
  the merger's report and a P1 ticket is filed; `scripts/q` then falls back by itself.
- Every role: a failure that looks like the queue's own fault (exit 125, a job lost,
  a wrong exit code, two heavy jobs overlapping) is a finding about this project. File
  a P1 ticket with the exact command and output, then rerun the command with the
  installed tool (`QRUN_DOGFOOD=0 scripts/q ...`).
- Every role: a queued job holds up every other agent on the machine, so keep it under 5
  minutes. To show that a fault is gone, repeat the one test for as many rounds as fit in
  that time, and prefer a test that provokes the fault directly over more rounds.
