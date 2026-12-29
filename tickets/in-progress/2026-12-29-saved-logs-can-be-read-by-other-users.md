---
title: Keep other users of the machine from reading saved logs and results
status: in-progress
milestone: 3. Released
priority: P2
area: logs
created: 2026-12-29
raised-by: agent
owner: loop-implementer
branch: 2026-12-29-saved-logs-can-be-read-by-other-users
rejections: 0
---

## Problem

The daemon's directory has mode 0700, "which keeps out other users" (`docs/features/daemon.md`, "Sandboxed agents"). The logs and results do not: `~/.cache/qrun/logs/` is made with mode 0755 and
its files with 0644 (umask 022; `new_log_file`, `save_output` and `save_result` in `src/cmd.rs`). They hold all that a job printed and its whole command line, also a token in it. No doc says so.

Who can reach them depends on the home folder. On the Mac where this was seen it is `drwxr-x---` with group `staff`, which is the group of ordinary accounts on macOS, and `~/.cache` is 0755. That another
account can read a log was not tried, because there is none to try it with.

P3: it takes a second account on the machine, and a later version can still change the mode of a folder that is there.

## Acceptance criteria

- [ ] A folder `logs/` that qrun makes has mode 0700, as the daemon's directory. The mode of one that is there is either changed too or left, and the log says why.
- [ ] A test shows the mode, and `docs/features/log.md`, "Saved files", states it.

## Notes

- `docs/research/2026-12-29-a-variable-with-a-space.md`, part 2.

## Log

- 2026-12-29: filed.
- 2026-12-29: raised to P2 by the orchestrator: best done before the first release, because later the folders of users are already there.
