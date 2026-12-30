---
title: On Linux, start the daemon again through the link that led to qrun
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

On Linux a command takes the path of its program from `/proc/self/exe` (`program` in `src/daemon.rs`), and the system gives the file itself there, not the link that led to it. With `bin/qrun -> v1/qrun`, an upgrade that turns the link to
`v2/qrun` and removes `v1` leaves nothing at the path that a `run` or `wait` from before the upgrade knows. If the daemon dies after that, the command ends with exit 125 (2 before 2026-12-30) and names `v1/qrun`, though `bin/qrun` is a good new qrun:

`qrun: the daemon is not available: cannot start .../v1/qrun: No such file or directory (os error 2); it was replaced or removed since this command began, log ...`

No job is lost: the next command starts the daemon, and the queued jobs go on. It was so before `2026-12-27-a-wait-that-outlives-an-upgrade-on-linux.md` too, which mended only a file that is replaced at its own path.

It matters for Homebrew on Linux and for tools that keep a folder for each version and a link to the current one. **The first release does not wait for it**: `scripts/install.sh` and `cargo install` put a plain file in place.

## Acceptance criteria

- [ ] With `bin/qrun -> v1/qrun`, a wait that was started as `bin/qrun` goes on after the link was turned to `v2/qrun`, `v1` was removed and the daemon was killed, and the daemon runs from `v2/qrun`. With and without a systemd user manager.
- [ ] It works also if the command was found through `PATH`, or called by a relative path and from another folder than the one the daemon starts in.
- [ ] If the way by which the command was called cannot be told for sure, it goes by the file, as today. What does not answer as qrun is still never started as the daemon.
- [ ] A test on Linux shows the first and fails without the change, and `docs/features/daemon.md`, "After an upgrade", says what happens with a link.

## Notes

- The first argument of a process is only what the caller says it is, so it needs a check: at the start of the command it has to lead to the same file as `/proc/self/exe`.
- `check_program` in `src/launch.rs` asks a changed file for its version before it is started.

## Log

- 2026-12-28: filed after the review of the ticket above.
