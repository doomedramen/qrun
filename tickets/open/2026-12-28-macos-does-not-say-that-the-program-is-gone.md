---
title: On macOS, say so when the qrun that would start the daemon again is gone or is another program
status: open
milestone: 4. After the release
priority: P3
area: daemon
created: 2026-12-28
raised-by: agent
owner: unassigned
branch:
rejections: 0
---

## Problem

If the file `qrun` is removed, or another program takes its place, while a `run` or `wait` goes on, and the daemon dies after that, launchd takes the definition and starts whatever is at the path, or nothing.
The command waits 10 seconds and ends with a line that says nothing of the cause: `qrun: the daemon is not available: no answer in 10s: cannot connect to .../socket: Connection refused (os error 61), log ...`. Another program has
then run with the argument `daemon`. Linux looks first and names the path (`check_program` in `src/launch.rs`).

To see it, with a copy of `qrun` in a folder of your own and a `QRUN_HOME` of your own: `./qrun run -- sleep 30 &`, `rm qrun` (or put a script there), then `kill -KILL` the process in `$QRUN_HOME/daemon/daemon.lock`.

Rare: an upgrade puts a qrun there again, and that works. No job is lost. The program that fails is the old one, so a cure helps only those who have the version with it.

## Acceptance criteria

- [ ] In both cases the command ends with one line that names the path, exit 125, and starts nothing that is not qrun.
- [ ] A wait that goes on through an upgrade starts the new qrun as before, also inside a sandbox, where launchd only starts a definition that it knows.
- [ ] A test on macOS shows the first, and `docs/features/daemon.md`, "After an upgrade", no longer says that macOS differs.

## Notes

- macOS has no `/proc/self/exe`: which file runs has to be remembered at the start of the command, or the program asked each time.
- `2026-12-27-a-wait-that-outlives-an-upgrade-on-linux.md` did it for Linux and left macOS as it was on purpose.

## Log

- 2026-12-28: filed by the implementer of the ticket above, who tried it with nothing, a folder and a script at the path.
