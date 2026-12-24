---
title: Prove that pueue's daemon can run inside our own binary
status: done
milestone: 1. Agreed behaviour
priority: P1
area: daemon
created: 2026-12-24
raised-by: human
owner: loop-implementer
branch: 2026-12-24-prove-built-in-daemon
rejections: 0
---

## Problem

The human decided that qrun carries its own pueue daemon
(`docs/decisions/2026-12-24-built-in-daemon.md`). So far that rests on reading pueue's
source (`docs/research/2026-12-24-queued-job-priority.md`, "Can qrun carry the daemon
itself?"). Before qrun is changed, a throwaway program has to show that it works and
what it costs.

## Acceptance criteria

Use a throwaway Cargo project in a temporary directory, with `pueue = "=4.0.5"` and the
version of `pueue-lib` it uses. Each point is shown in a finding, with the code or
command used and its result.

- [x] The program runs the daemon in its own process (`pueue::daemon::run`) with a
      private config, socket and state directory, while the machine's own pueue daemon
      goes on undisturbed.
- [x] With the blocking client of `pueue-lib`: create a group with a limit, add a job
      with a directory and an environment, read the state, wait for the end, get the
      exit code, kill a running job, remove a queued one.
- [x] A job's output is read from the daemon's log file byte for byte, also when it is
      not UTF-8, and also while the job still runs.
- [x] Two daemons started at the same moment on one directory: what happens to the
      second.
- [x] The daemon is stopped with SIGTERM, and in another run with SIGKILL, while one job
      runs and one is queued: the state of both jobs and of their group after a restart,
      and whether the running job's process is still alive.
- [x] macOS: launched with `launchctl bootstrap` and `ProcessType` `Interactive` from a
      plist outside `~/Library/LaunchAgents`, a job has the priority of an ordinary
      shell (`ps -o pri=`).
- [x] The cost: number of crates, time of a clean and of an incremental release build,
      size of the release binary, and any dependency whose licence is not permissive.
- [x] The finding is `docs/research/2026-12-24-built-in-daemon-proof.md`, linked from
      the index in `docs/research/README.md`. It ends with a verdict (go, or what stands
      in the way) and the surprises that matter to the tickets
      `2026-12-24-built-in-daemon.md`, `2026-12-24-typed-pueue-client.md` and
      `2026-12-24-daemon-reduced-priority.md`.
- [x] Where the proof contradicts `docs/features/daemon.md` or `docs/architecture.md`,
      that doc is corrected in the same branch. If it contradicts the decision itself,
      this ticket is parked for the human.
- [x] Asked for by the orchestrator while the work ran: after SIGKILL of the daemon, the
      finding says whether the job has a process group of its own and whether its id is
      stored; what state the job gets and whether the queued job starts beside it; whether
      launchd ends the job; and whether a `flock` on a file inherited from the daemon is
      free only once the last process of the job is gone.
- [x] Nothing changes in `src/`, `tests/` or `Cargo.toml`.

## Notes

- Never stop or reconfigure the machine's pueue daemon (launchd label
  `dev.qrun.pueued`): jobs of other projects run in it.
- Stop every daemon and unload every launchd job you started. The log shows that none
  is left.
- macOS limits the path of a Unix socket to 103 bytes; temporary directories there are
  long.

## Log

- 2026-12-24: filed.
- 2026-12-24: done. The finding is `docs/research/2026-12-24-built-in-daemon-proof.md`,
  with the commands and results of every criterion; verdict: go. The orchestrator asked
  for four more facts on a crash; they are the criterion added above and the section
  "After SIGKILL, in detail".
  - No doc was corrected: nothing in `docs/features/daemon.md`, `docs/architecture.md` or
    the decision is contradicted. That a job outlives a killed daemon is covered by the
    section "After a crash", now on `main`.
  - Raised `tickets/open/2026-12-24-ship-dependency-licences.md` (one MPL-2.0 crate).
  - Checks: `cargo build` ok; `cargo clippy --all-targets -- -D warnings` ok;
    `cargo fmt --check` ok; `agentq run -g heavy -- cargo test` exit 0, 17 passed.
  - Nothing of the proof is left running: `pgrep -fl 'release/proof'` and
    `launchctl list | ggrep qrun.proof` print nothing. The machine's daemon is still
    process 42434, started 12:31:29.
  - Seen and left alone, not from this ticket: a launchd label
    `dev.qrun-research.sbx.ks70741` with no process.
- 2026-12-24: closed and merged. Added the finding
  `docs/research/2026-12-24-built-in-daemon-proof.md` (verdict go), its index line and the
  licence ticket; no code changed. Review: approve, no follow-ups. The reviewer's rerun
  differed in degree on one point: `pueue.pid` named the wrong daemon in 1 of 40 rounds,
  where the finding has 50 of 240. Checks after the rebase: `cargo build` ok;
  `agentq run -g heavy -- cargo test` exit 0; `cargo clippy --all-targets -- -D warnings`
  ok; `cargo fmt --check` ok.
