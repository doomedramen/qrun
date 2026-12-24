---
title: Warn when the pueue daemon runs at reduced macOS priority, and ship a setup that does not
status: open
milestone: 1. Agreed behaviour
priority: P1
area: queue
created: 2026-12-24
raised-by: human
owner: unassigned
branch:
rejections: 0
blocked-by: 2026-12-24-rename-to-qrun.md
---

## Problem

On macOS, a pueue daemon started with `brew services start pueue` is throttled by
launchd, and every job inherits that. Under load a queued job got 7 to 13 times less
CPU than the same job in a shell
(`docs/research/2026-12-24-queued-job-priority.md`). A benchmark run through qrun then
gives a wrong result, which is the very thing qrun exists to prevent (`docs/goals.md`,
"The goal"). `README.md` and the "daemon is not running" hints in `src/pueue.rs` tell
people to use exactly that command. The human asked for this to be settled before
other work.

## Acceptance criteria

- [ ] The repository ships a LaunchAgent for `pueued` with `ProcessType`
      `Interactive`. `README.md` (Install, macOS) gives the commands that stop the
      Homebrew service and load this one, and says in one sentence why
      `brew services start pueue` is not enough.
- [ ] The "daemon is not running" hint no longer sends a macOS user to a throttled
      daemon. It is still one line with a command that works.
- [ ] On macOS, `run` and `submit` print one line on stderr when the daemon runs below
      the priority of an ordinary process. It names the effect and where the fix is.
      Nothing is printed when the priority is normal, or on Linux.
- [ ] The check never makes a command fail: if the daemon's process or its priority
      cannot be read, nothing is printed.
- [ ] Unit tests cover the deciding function (reduced, normal, unknown).
- [ ] The log shows, with the commands used, the priority of a queued job under a
      private daemon launched with and without the shipped `ProcessType`, and the
      warning appearing in the second case only.
- [ ] `docs/architecture.md`, `docs/features/run.md` and
      `docs/features/submit-wait.md` describe the setup and the line.

## Notes

- `docs/decisions/2026-12-24-stay-on-pueue.md` holds the decision and what was tried.
- `ps -o pri=` shows 20 for a throttled daemon and its jobs, 31 for an ordinary shell.
  pueue writes its process id to `pueue.pid` in its runtime directory.
- Never restart or reconfigure the shared daemon to test this: other projects' jobs
  run in it. Load private daemons from a temporary directory with
  `launchctl bootstrap gui/$(id -u) FILE`, with their own `-c` config, and remove them
  with `launchctl bootout`.

## Log

- 2026-12-24: filed.
