---
title: On Linux without systemd, keep the daemon out of the process tree of the run that starts it
status: in-progress
milestone: 2. Hardened
priority: P1
area: daemon
created: 2026-12-25
raised-by: agent
owner: loop-implementer
branch: 2026-12-25-daemon-dies-with-the-run-that-started-it
rejections: 0
blocked-by: 2026-12-24-linux-daemon-outlives-its-caller.md
---

## Problem

Where no systemd user manager answers, as in most containers, `detached` in `src/launch.rs` starts the daemon with
`setsid`, but as a direct child of the calling `qrun`. While that `run` or `wait` blocks, the daemon and all
running jobs are its descendants.

Claude Code (since 2.1.257) and Gemini CLI end a command together with all its descendants, also those in another
session. So when a harness stops that one `run`, at a time limit or because the user interrupts, the daemon
ends and every running job is killed, those of other agents too. `docs/features/run.md` ("Errors") promises
that the task goes on when `run` is killed, and `docs/goals.md` names a lost job under "Must never happen".

Shown on macOS with the Linux process tree built by hand, once with the steps of Gemini CLI 0.74.1 and once
with Claude Code 2.1.355 itself: `docs/research/2026-12-25-when-a-harness-stops-a-wait.md`, part 1. Not tried on
Linux. With a process between that ends at once ("two forks"), daemon and jobs survived both.

To see it on macOS (`Q` is the built `qrun`, `QRUN_HOME` a folder of your own; the same tree as on Linux):

```python
import os, time
if os.fork() == 0:
    os.setsid()
    os.execv(Q, [Q, "daemon"])
time.sleep(1.5)
os.execv(Q, [Q, "run", "--", "sh", "-c", "sleep 20; exit 4"])
```

Queue a second job in another group with `qrun submit`, collect all descendants of this process with
`pgrep -P`, send them TERM and, 200 ms later, KILL. `qrun wait` then says `killed (exit 137)` for both jobs.

## Acceptance criteria

- [ ] First, shown on Linux without a user manager (`.loop/local.md` says how): the parent of the daemon while the
      first `run` waits, and what the steps above do to both jobs. The log has the commands and their output.
- [ ] A detached daemon is no descendant of the command that started it, from the moment that command goes on.
      The same holds for a daemon that a blocked `run` or `wait` starts again.
- [ ] A daemon that ends at once is still noticed as fast, and reported in the same words, as today:
      `src/daemon.rs` learns it from the `Child` that `detached` returns.
- [ ] No zombie process is left behind while the `run` waits.
- [ ] The check for a sandbox that would kill the daemon, from the ticket in `blocked-by`, still works.
- [ ] A test on Linux ends the first `run` and all its descendants. The daemon and a second job go on. It fails on
      the commit before the change.
- [ ] `docs/features/daemon.md`, "How it is launched", says it and names the test.

## Notes

- launchd and systemd start the daemon as a child of their own, so they are not affected. With launchd, Claude Code
  stopped the `run` that had started the daemon, and daemon and job went on.
- In a container whose process 1 does not collect ended processes, a daemon that ends stays as a zombie. Its
  process id then still exists: check that nothing takes it for alive.

## Log

- 2026-12-25: filed from the research turn on agent harness conventions.
