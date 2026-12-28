---
title: On Linux, let a wait that goes on through an upgrade start the daemon again
status: in-progress
milestone: 3. Released
priority: P1
area: daemon
created: 2026-12-27
raised-by: agent
owner: loop-implementer
branch: 2026-12-27-a-wait-that-outlives-an-upgrade-on-linux
rejections: 0
---

## Problem

If the file `qrun` is replaced while a `run` or `wait` goes on, and the daemon dies after that, the command ends with exit 2 and does not start the daemon again. Linux then gives the path of the
running program as `.../qrun (deleted)`, and `definition` in `src/daemon.rs` takes it from `current_exe`:

`qrun: the daemon is not available: systemd does not start it: Failed to find executable .../qrun (deleted): No such file or directory, log ...`

Without a systemd user manager: `cannot start it: No such file or directory (os error 2)`. `docs/features/daemon.md`, "When the daemon goes away", promises that the command starts the daemon again
and goes on waiting. The queue stands still until the next command.

To see it on Linux, with a copy of `qrun` in a folder of your own and a `QRUN_HOME` of your own:

1. `./qrun run -- sleep 30 &`, then `./qrun run -- echo second &`.
2. `cp qrun fresh && mv fresh qrun`.
3. `kill -KILL` the process in `$QRUN_HOME/daemon/daemon.lock`.

Without step 2 the first prints `killed (exit 137)` and the second `ok`. macOS is not affected: it gives the path as it was.

**The release waits for this**: it is rare, and no job is lost, but it cannot be mended later for those who have 0.2.0, because the old program is the one that
fails. So it is done before.

## Acceptance criteria

- [ ] After the steps above, with and without a systemd user manager, both commands go on as they do without step 2. The daemon is started from the file that is at the path now.
- [ ] If there is no file at the path any more, the command ends with one line that names the path, exit 2, as today.
- [ ] A test on Linux shows the first and fails without the change.
- [ ] `docs/features/daemon.md`, "After an upgrade", says what a wait does that was started before the upgrade, also when the new version has a daemon that it cannot talk to (exit 2; the job stays in
      the queue).

## Notes

- `docs/research/2026-12-27-what-0-2-0-fixes-for-good.md`, part 2.

## Log

- 2026-12-27: filed by the research turn on the pueue boundary.
- 2026-12-27 (orchestrator): before the release, because an installed 0.2.0 can never be mended in this.
