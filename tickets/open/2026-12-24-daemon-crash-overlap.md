---
title: Never let two jobs overlap after a daemon crash
status: open
milestone: 1. Agreed behaviour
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

When the daemon dies without stopping its jobs (SIGKILL, out of memory, a panic), the job
it was running may live on. The next daemon takes it for dead and starts the next job, so
two heavy jobs overlap ("Must never happen" in `docs/goals.md`). What really happens is
in `docs/research/2026-12-24-built-in-daemon-proof.md`; what has to happen is in
`docs/features/daemon.md` ("After a crash").

## Acceptance criteria

- [ ] The daemon is killed with SIGKILL while one job runs and another waits. The first
      job has started a child process of its own. The waiting job does not start before
      all processes of the first job are gone, that is, the ones `cancel` would end.
- [ ] The first job is reported as killed, exit 137, both to a `run` that was blocked on
      it and to a `wait` that comes later. The waiting job then runs and is reported as
      usual.
- [ ] The same holds when both jobs came from `submit` and nobody was waiting: the next
      command puts it right.
- [ ] A process that has nothing to do with qrun is never ended, also when it has been
      given the process id of an old job.
- [ ] Each behaviour above has a test on a private daemon, and each fails on the commit
      before the change. What cannot be provoked is unit-tested (`docs/goals.md`,
      "Quality bar").
- [ ] The "not yet built" note is gone from "After a crash" in `docs/features/daemon.md`.

## Notes

- `docs/decisions/2026-12-24-crash-fix-in-milestone-1.md`.
- Two building blocks to weigh: a lock on a file that every job inherits from the daemon
  is free only when the last process of the job is gone, and needs no process ids;
  ending those processes needs a record of their process group.
- This is checked on macOS. Linux, with and without systemd, follows in milestone 2.

## Log

- 2026-12-24: filed for milestone 2, together with the upgrade of the daemon.
- 2026-12-24: the human moved it into milestone 1.
