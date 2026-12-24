---
title: Prove that pueue's daemon can run inside our own binary
status: in-progress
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

- [ ] The program runs the daemon in its own process (`pueue::daemon::run`) with a
      private config, socket and state directory, while the machine's own pueue daemon
      goes on undisturbed.
- [ ] With the blocking client of `pueue-lib`: create a group with a limit, add a job
      with a directory and an environment, read the state, wait for the end, get the
      exit code, kill a running job, remove a queued one.
- [ ] A job's output is read from the daemon's log file byte for byte, also when it is
      not UTF-8, and also while the job still runs.
- [ ] Two daemons started at the same moment on one directory: what happens to the
      second.
- [ ] The daemon is stopped with SIGTERM, and in another run with SIGKILL, while one job
      runs and one is queued: the state of both jobs and of their group after a restart,
      and whether the running job's process is still alive.
- [ ] macOS: launched with `launchctl bootstrap` and `ProcessType` `Interactive` from a
      plist outside `~/Library/LaunchAgents`, a job has the priority of an ordinary
      shell (`ps -o pri=`).
- [ ] The cost: number of crates, time of a clean and of an incremental release build,
      size of the release binary, and any dependency whose licence is not permissive.
- [ ] The finding is `docs/research/2026-12-24-built-in-daemon-proof.md`, linked from
      the index in `docs/research/README.md`. It ends with a verdict (go, or what stands
      in the way) and the surprises that matter to the tickets
      `2026-12-24-built-in-daemon.md`, `2026-12-24-typed-pueue-client.md` and
      `2026-12-24-daemon-reduced-priority.md`.
- [ ] Where the proof contradicts `docs/features/daemon.md` or `docs/architecture.md`,
      that doc is corrected in the same branch. If it contradicts the decision itself,
      this ticket is parked for the human.
- [ ] Nothing changes in `src/`, `tests/` or `Cargo.toml`.

## Notes

- Never stop or reconfigure the machine's pueue daemon (launchd label
  `dev.qrun.pueued`): jobs of other projects run in it.
- Stop every daemon and unload every launchd job you started. The log shows that none
  is left.
- macOS limits the path of a Unix socket to 103 bytes; temporary directories there are
  long.

## Log

- 2026-12-24: filed.
