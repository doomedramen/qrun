---
title: Prevent overlap after a daemon crash, and replace a daemon left by an older qrun
status: open
milestone: 2. Hardened
priority: P1
area: daemon
created: 2026-12-24
raised-by: agent
owner: unassigned
branch:
rejections: 0
blocked-by: 2026-12-24-typed-pueue-client.md, 2026-12-24-daemon-reduced-priority.md
---

## Problem

Two cases the built-in daemon (`docs/features/daemon.md`) leaves open:

1. **Crash.** When the daemon dies without stopping its jobs (SIGKILL, out of memory, a
   panic), a running job may live on. The next daemon takes it for dead and starts the
   next job, so two heavy jobs overlap ("Must never happen" in `docs/goals.md`). What
   really happens is in `docs/research/2026-12-24-built-in-daemon-proof.md`.
2. **Upgrade.** After an upgrade of qrun, the daemon of the old version keeps running
   until the machine restarts. The docs do not say what happens then.

## Acceptance criteria

- [ ] A test kills the daemon with SIGKILL while one job runs and another waits. The
      waiting job does not start before the first job's processes are gone.
- [ ] `docs/features/daemon.md` says what happens after an upgrade, and it is built. At
      least: the old daemon finishes the jobs it holds, no job is lost, two daemons never
      run jobs at the same time, and the user has to do nothing.
- [ ] Tests cover both, and each fails on the commit before the change.

## Notes

One option for the upgrade: the daemon exits by itself after a time with nothing to do,
which also leaves no idle process on people's machines. Decide by the procedure in
`docs/decisions/README.md`.

## Log

- 2026-12-24: filed.
