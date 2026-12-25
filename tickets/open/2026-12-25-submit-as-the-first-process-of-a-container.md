---
title: Lose no job without a word when qrun submit is process 1, and say how to get past a lost daemon
status: open
milestone: 2. Hardened
priority: P2
area: daemon
created: 2026-12-25
raised-by: agent
owner: unassigned
branch:
rejections: 0
blocked-by: 2026-12-25-daemon-dies-with-the-run-that-started-it.md, 2026-12-24-linux-second-daemon-beside-a-lost-one.md
---

## Problem

When process 1 of a process-id namespace ends, the kernel ends everything in it. If that process is
`qrun submit`, the daemon it started and the job end with it. `submit` prints an id, exits 0, and the job is
lost without a word. `src/sandbox.rs` notices bubblewrap by the kernel's death signal, which is not set here.

Seen in the review of `2026-12-24-linux-daemon-outlives-its-caller`:

- `bwrap --unshare-pid --as-pid-1 -- qrun submit ...`: an id, exit 0, the job is lost.
- `docker run IMAGE qrun submit ...`: an id, exit 0, and the container ends with it.

Neither is in the list "Not recognised" in `docs/features/daemon.md`, nor in the decision record
`docs/decisions/2026-12-25-no-daemon-where-the-sandbox-kills-it.md`.

A second case, by reading only: a command that uses a daemon which already runs in another sandbox gets no
warning, though its job ends when that sandbox does.

Three small points about the refusal beside a lost daemon, from the review of `2026-12-24-linux-second-daemon-beside-a-lost-one`:  - The line names the process, but not that its directory is gone, nor that `kill PID` is the way out (`launch_and_wait` in `src/daemon.rs`, on macOS too). After `kill PID` the next command works (tried on Linux). - By reading: if the lost daemon ends during the wait and the new one is slow, the line still names the old process, because `from` is not cleared on `Launched::Started`. - `is_daemon` in `src/lost.rs` accepts any program whose name begins with `qrun`. A foreign `qrunner daemon` with the same `HOME` would block all work. `qrun` or `qrun-*` is enough. 
## Acceptance criteria

- [ ] `submit` as process 1 that would start a daemon of its own does not print an id with exit 0 for a job that
      cannot survive it. It refuses or warns, in the way the decision record chose for bubblewrap.
- [ ] `run` as process 1 works as before: the job has ended when `run` does.
- [ ] A shell, an init program or a harness as process 1, with qrun under it, gets no new message.
- [ ] A daemon outside the namespace that can be reached is used as before.
- [ ] The case of a daemon in another sandbox is tried once on Linux, within the rule of `.loop/local.md`. Then it
      is fixed if that is simple, or listed in `docs/features/daemon.md` as not recognised.
- [ ] The refusal beside a lost daemon says in one line that its directory is gone and what to do, on both systems, and doing it works. It never names a process that has ended. - [ ] A program that is not qrun but whose name begins with `qrun` is not taken for a lost daemon.
- [ ] `docs/features/daemon.md` and the decision record say what holds. A test on Linux fails on the commit before
      the change.

## Log

- 2026-12-25: filed from the review of `2026-12-24-linux-daemon-outlives-its-caller`.
- 2026-12-25: took in the follow-ups of `2026-12-24-linux-second-daemon-beside-a-lost-one`, small and in the same files.
