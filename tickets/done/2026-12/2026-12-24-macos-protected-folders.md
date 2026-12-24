---
title: Check that queued jobs can use Documents, Desktop and Downloads on macOS
status: done
milestone: 2. Hardened
priority: P3
area: daemon
created: 2026-12-24
raised-by: agent
owner: unassigned
branch:
rejections: 0
blocked-by: 2026-12-24-ci-on-github.md
---

## Problem

macOS protects `~/Documents`, `~/Desktop`, `~/Downloads` and external volumes. It gives access to the
app that is responsible for a process. A command in a terminal uses the terminal's permission. launchd
starts the daemon, so `qrun` itself is probably the responsible program. A job in a project under
`~/Documents` could then fail with "Operation not permitted" or make macOS ask the user, although the
same command works in the shell. An unsigned or ad hoc signed binary may be asked about again after
every new build. Not run.

## Acceptance criteria

- [x] The log says what happens to `qrun run -C ~/Documents/x -- ls` where qrun has no permission yet, and
      again after `qrun` was rebuilt and its daemon restarted. Or it names Apple's documentation that
      settles it, and says that it was not run.
- [ ] If a job can fail for this reason, `docs/features/daemon.md` and the README say so and say what to
      allow.

## Notes

- **Do not try it on this Mac.** It can open a dialog on the user's screen, and only the user may answer
  that. The macOS runner of the CI is a place to try it, in a step of its own that is taken out again. Its
  image may have permissions of its own set, so say in the log what the runner allows a plain shell.

## Log

- 2026-12-24: filed while building the launch through launchd.
- 2026-12-24: plan of milestone 2: `P3`, because no "Done when" line needs it; where to try it added.
- 2026-12-24 (orchestrator): it changes no code, so a research turn takes it ("Topics" in `docs/research/README.md`); do not claim it.
- 2026-12-24 (research turn): closed. The finding is `docs/research/2026-12-24-macos-protected-folders.md`. No
  job was run in a protected folder. First criterion: met by its second half. Apple documents that macOS asks, and that
  a new ad hoc signed build counts as a new program; that `qrun` counts as the program was seen by asking the system which
  process is responsible for a job of a trial daemon. The dialog itself is only likely. Second criterion: not done here.
  The sentences for `docs/features/daemon.md` and the README are now a criterion of
  `tickets/open/2026-12-24-linux-daemon-outlives-its-caller.md`, so nothing is left to do in this ticket.
