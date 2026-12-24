---
title: Keep a queue file that cannot be read, and say what to do after a crash
status: in-progress
milestone: 2. Hardened
priority: P1
area: daemon
created: 2026-12-24
raised-by: agent
owner: loop-implementer
branch: 2026-12-24-unreadable-queue-file
rejections: 0
---

## Problem

When the daemon cannot read `state.json` (damaged, or in the format of another pueue version), pueue
starts with an empty queue and overwrites the file. `status` then says `queue empty`, exit 0. Queued
jobs disappear without a word, which `docs/goals.md` lists under "Must never happen". Steps to see it,
with a private `QRUN_HOME`: queue two jobs, SIGKILL the daemon, `truncate -s 0
$QRUN_HOME/daemon/state.json`, run `qrun status`.

Two smaller faults of the start after a crash are in the last two criteria.

## Acceptance criteria

- [ ] An unreadable `state.json` is renamed, not overwritten. The daemon starts with an empty queue, and
      the command that started it prints one line on stderr that names the kept file
      (`docs/features/daemon.md`, "After an upgrade"). Later commands print nothing about it.
- [ ] A missing `state.json` is not an error and prints nothing.
- [ ] The jobs that a dead daemon left running are ended in this case too, as today, and a new job gets
      an id that was never used.
- [ ] When the daemon cannot tell whether a process group is a job of a daemon that died, the line says
      what to do: look at group N, then `kill -KILL -- -N`, with `sudo` if needed. Today it says only
      "cannot tell whether process group N is a job of a daemon that died; no job starts before it is
      gone", while every command takes 3 s and exits 2.
- [ ] A job that runs a setuid program which the user may end (seen with `top`) does not block the queue
      after a crash, because `cancel` can end it too. Or, if that cannot be told apart safely, a new
      decision record says so for setuid programs, as
      `docs/decisions/2026-12-24-end-jobs-of-a-dead-daemon.md` does for programs of another user.
- [ ] Each behaviour has a test that fails on the commit before the change.
- [ ] A job that was running when the daemon was killed is reported as killed (exit 137) also when the
      first start after that fails after `take_over`, with a test.

## Notes

- `docs/research/2026-12-24-pueue-faults-that-reach-qrun.md`, part 4. A user of pueue lost a queue this
  way between 3.x and 4.0.
- `take_over` in `src/jobs.rs` reads the same file before pueue does; `run` in `src/daemon.rs` calls it.
- The daemon tells the command that started it only through `daemon.log` (`last_error` in
  `src/daemon.rs`), and only when it fails.
- Reproduced in the review of `2026-12-24-queue-file-cannot-be-saved`: `kill -9` the daemon while a job
  runs, then let the next start fail after `take_over` (a directory in the place of `daemon/pueue.yml`).
  The start after that reports the job as `result unknown` (125); "After a crash" in
  `docs/features/daemon.md` says killed (137). Cause: `Left::settle` in `src/jobs.rs` does not write down
  jobs it knows were killed, and `pueue.pid` is already deleted. Fix: write `Killed` for them.

## Log

- 2026-12-24: split from `2026-12-24-daemon-upgrade.md` in the plan of milestone 2. The last two
  behaviours came there from the review of `2026-12-24-daemon-crash-overlap`.
- 2026-12-24: one more criterion from the review of `2026-12-24-queue-file-cannot-be-saved`.
