---
title: Never let two jobs overlap after a daemon crash
status: review
milestone: 1. Agreed behaviour
priority: P1
area: daemon
created: 2026-12-24
raised-by: agent
owner: loop-implementer
branch: 2026-12-24-daemon-crash-overlap
rejections: 1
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
- [ ] When `daemon/` was deleted under a live daemon and a second one was started, the
      "another daemon is running" message names the pid of the process to end (for
      example kept in `daemon.lock`).
- [ ] The same holds when the daemon ends by a panic. pueue then removes `pueue.pid` and
      the socket itself and leaves the jobs running. To provoke it: `chmod 500` on
      `daemon/task_logs` while a job runs in one group, then queue a job in another.
- [ ] A process left behind by a job that had already ended well does not keep the next
      daemon from running jobs.
- [ ] When a restarted daemon has jobs left to start, every group has the limit from the
      config file (1 if it is not in the file) before any command lets its jobs go on. That
      holds for `status`, `wait`, `log`, `cancel` and a `run` in another group too, not only
      for `run` and `submit` in that group. What these commands do when the config file is
      bad is decided and written in `docs/features/groups.md`; jobs never overlap because
      of it.

## Notes

- `docs/decisions/2026-12-24-crash-fix-in-milestone-1.md`.
- Two building blocks to weigh: a lock on a file that every job inherits from the daemon
  is free only when the last process of the job is gone, and needs no process ids;
  ending those processes needs a record of their process group.
- This is checked on macOS. Linux, with and without systemd, follows in milestone 2.

## Log

- 2026-12-24: filed for milestone 2, together with the upgrade of the daemon.
- 2026-12-24: the human moved it into milestone 1.
- 2026-12-24: from the review of `2026-12-24-built-in-daemon.md`: with `daemon/` deleted
  under a live daemon, the next command starts a second one, and when the old one stops,
  the new one's socket and `pueue.pid` are gone. Every command then fails with "another
  daemon is running", exit 2, until that process is found and killed by hand.
- 2026-12-24: two criteria added from the research on job queues
  (`docs/research/2026-12-24-pueue-faults-that-reach-qrun.md`, parts 3 and 5). The panic was
  run: a new job started in the group of a job that was still alive. The process left
  behind matters if jobs inherit a lock: it holds that lock too. That was not run.
- 2026-12-24: one criterion added (the limit of every group after a restart), passed on by
  the orchestrator from the review of `2026-12-24-config-sets-group-limit.md`, because it is
  the same code. Steps that show the fault: `t = 2` in the config; submit two `sleep 30.N`
  and two different 2-second jobs to `t`; SIGTERM the daemon; set `t = 1`; run
  `qrun status`, `qrun wait 3` or `qrun run -g u -- echo hi`. Each time both 2-second jobs
  start within 10 ms of each other. With `qrun submit -g t -- true` they run one after the
  other.
