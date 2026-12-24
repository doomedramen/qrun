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
- Every role: to try qrun on Linux you may use OrbStack on this Mac (the human, 2026-12-24,
  [ticket](../tickets/done/2026-12/2026-12-24-how-agents-run-linux.md)), within these limits:
  - You may start OrbStack, create one Ubuntu machine named `qrun-linux`, download an Ubuntu image and
    a Rust toolchain for it, and run throwaway containers. Use the machine if it is there already.
    Remove each container when you are done with it; the machine stays.
  - Touch no other machine, container, image or volume, and no setting of OrbStack. Remove things by
    name only, never with a `prune`.
  - Before you start it, look whether it runs. If you started it, create the file
    `.loop/worktrees/orbstack/started-by-the-loop` in the main checkout (it is not committed). While you use OrbStack,
    keep a file named after your ticket in the same folder, and delete it when you are done. If
    `started-by-the-loop` is there and no other file is, delete it and stop OrbStack. If OrbStack was
    running before, leave it running.
  - A build there goes into a folder of the machine itself, never into the `target/` of a checkout,
    which holds the programs for the Mac. The test suite is a heavy command there too (L9).
