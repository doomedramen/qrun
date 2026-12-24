---
title: Let the daemon end itself when idle, so that an upgrade takes effect
status: in-progress
milestone: 2. Hardened
priority: P1
area: daemon
created: 2026-12-24
raised-by: agent
owner: loop-implementer
branch: 2026-12-24-daemon-upgrade
rejections: 1
---

## Problem

After an upgrade of qrun, the daemon of the old version keeps running until the machine
restarts, so a fix in the daemon's part never arrives. One daemon serves the agents of several
projects, and stopping it kills their jobs, so a newer command must not replace it. What happens
instead is decided: `docs/features/daemon.md` ("After an upgrade") and
`docs/decisions/2026-12-24-daemon-ends-itself-when-idle.md`. It is not built.

An upgrade also changes the path or the build that launchd's definition names, and replacing
that definition has two faults (`launchd()` in `src/launch.rs`), see the last two criteria.

## Acceptance criteria

- [ ] A daemon that has held no unfinished task for 10 minutes ends as it does on SIGTERM. A
      finished task that nobody collected does not keep it alive, and `wait` still gives its
      result from the next daemon.
- [ ] A queued, running, paused or stashed task keeps it alive, however long.
- [ ] No job is lost, killed or run twice when commands queue jobs at the moment the daemon
      ends itself. The daemon holds the commands' lock file from its last look until its end. The
      test shortens the 10 minutes in a way that is not a documented setting.
- [ ] A command that meets a running daemon of another build uses it and never signals it. Tested
      with a job of "another agent" running: the job ends with its own code.
- [ ] If the greeting of the daemon names a pueue version that this qrun does not know, the command
      sends nothing more: one line as in `docs/features/daemon.md`, exit 2. The choice is a function
      of its own with a unit test; the relay in `tests/integration.rs` can stand in for such a daemon.
- [ ] The README ("Install") says how to upgrade: install the new version, nothing else. It says that
      the daemon ends by itself, and that a daemon from before this change does not.
- [ ] When qrun removes an old launchd definition and launchd answers
      `Boot-out failed: 3: No such process`, the definition is gone, as wanted: the command goes on
      and launches the daemon. Today it gives up with exit 2: `qrun: the daemon is not available:
      launchd keeps an old definition of it: Boot-out failed: 3: No such process`.
- [ ] When launchd refuses a new definition (`bootstrap`, as from inside a sandbox), the one that was
      loaded before can still be started afterwards. Today `launchd.plist` is deleted and the old
      definition is unloaded before launchd has accepted the new one.
- [ ] Each behaviour has a test that fails on the commit before the change.

## Notes

- `connect` in `src/pueue.rs` reads the greeting and does not look at it.
- Which files both versions share, and what may not change in them: `docs/architecture.md`, "Two
  versions at once".
- Never try this on the machine's own daemon: it holds the jobs of other projects. Use a
  `QRUN_HOME` of your own.
- The unreadable queue file, once part of this ticket, is now
  `2026-12-24-unreadable-queue-file.md`.

## Log

- 2026-12-24: filed, together with the case of a daemon crash.
- 2026-12-24: the human moved the crash into milestone 1, as
  `2026-12-24-daemon-crash-overlap.md`; this ticket kept the upgrade.
- 2026-12-24: plan of milestone 2: the behaviour decided. The unreadable queue file and two leftovers
  of the crash ticket moved to a ticket of their own. The criterion on a refused definition came from
  `2026-12-24-say-when-a-sandbox-blocks-qrun.md` (first seen in the review of
  `2026-12-24-daemon-reduced-priority.md`: with the daemon stopped, a second path of the binary under
  `sandbox-exec` exited 2, and the original path could then not start the daemon from that sandbox).
- 2026-12-24: criterion on `No such process` added by the orchestrator. Seen once in the test
  `the_queue_goes_on_after_the_daemon_was_stopped`, when something else unloaded the job at the same
  moment.
