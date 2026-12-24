---
title: Replace a daemon left by an older qrun
status: open
milestone: 2. Hardened
priority: P1
area: daemon
created: 2026-12-24
raised-by: agent
owner: unassigned
branch:
rejections: 0
blocked-by: 2026-12-24-daemon-crash-overlap.md
---

## Problem

After an upgrade of qrun, the built-in daemon (`docs/features/daemon.md`) of the old
version keeps running until the machine restarts. The docs do not say what happens then.

## Acceptance criteria

- [ ] `docs/features/daemon.md` says what happens after an upgrade, and it is built. At
      least: the old daemon finishes the jobs it holds, no job is lost, two daemons never
      run jobs at the same time, and the user has to do nothing.
- [ ] A `state.json` that the daemon cannot read (another format in a newer pueue, or a
      damaged file) never makes the queue disappear without a word: the file is kept, and
      one line says so. Today pueue starts with an empty queue, and `status` says
      `queue empty`, exit 0.
- [ ] Tests cover it, and each fails on the commit before the change.

## Notes

One option: the daemon exits by itself after a time with nothing to do, which also leaves
no idle process on people's machines. Decide by the procedure in
`docs/decisions/README.md`.

## Log

- 2026-12-24: filed, together with the case of a daemon crash.
- 2026-12-24: the human moved the crash into milestone 1. It is now
  `2026-12-24-daemon-crash-overlap.md`; this ticket keeps the upgrade.
- 2026-12-24: the criterion on an unreadable `state.json` added from
  `docs/research/2026-12-24-pueue-faults-that-reach-qrun.md`, part 4. pueue 4.0 could not
  read the file of 3.x, and a user lost a queue. To see it: SIGKILL the daemon,
  `truncate -s 0 state.json`, run `qrun status`.
