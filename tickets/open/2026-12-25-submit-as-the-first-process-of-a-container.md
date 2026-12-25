---
title: Do not lose a job without a word when qrun submit is the first process of a sandbox or container
status: open
milestone: 2. Hardened
priority: P2
area: daemon
created: 2026-12-25
raised-by: agent
owner: unassigned
branch:
rejections: 0
blocked-by: 2026-12-25-daemon-dies-with-the-run-that-started-it.md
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

## Acceptance criteria

- [ ] `submit` as process 1 that would start a daemon of its own does not print an id with exit 0 for a job that
      cannot survive it. It refuses or warns, in the way the decision record chose for bubblewrap.
- [ ] `run` as process 1 works as before: the job has ended when `run` does.
- [ ] A shell, an init program or a harness as process 1, with qrun under it, gets no new message.
- [ ] A daemon outside the namespace that can be reached is used as before.
- [ ] The case of a daemon in another sandbox is tried once on Linux, within the rule of `.loop/local.md`. Then it
      is fixed if that is simple, or listed in `docs/features/daemon.md` as not recognised.
- [ ] `docs/features/daemon.md` and the decision record say what holds. A test on Linux fails on the commit before
      the change.

## Log

- 2026-12-25: filed from the review of `2026-12-24-linux-daemon-outlives-its-caller`.
