---
title: Let five rare errors name what is wrong and what to do
status: in-progress
milestone: 3. Released
priority: P3
area: cli
created: 2026-12-29
raised-by: agent
owner: loop-implementer
branch: 2026-12-29-error-lines-that-do-not-name-the-cure
rejections: 0
---

## Problem

Each ends as documented, with one line, but the line leads nowhere:

1. A `QRUN_HOME` on a macOS volume that ignores owners, as `hdiutil attach` mounts an image: `launchd refuses to start the daemon (Bootstrap failed: 5: Input/output error), log .../daemon.log`, 6 of 6. That log does not exist, and nothing says that the volume is the reason. With `-owners on`
   it works, 3 of 3. (`load` in `src/launch.rs`)
2. A user without a folder to write to (`docker run -u 1234 alpine`): `cannot lock /.cache/qrun/lock: Permission denied (os error 13), log /.local/state/qrun/daemon.log`. The cure is `QRUN_HOME`, and the log cannot exist. (`cannot_lock` in `src/daemon.rs`)
3. An image without `/bin/sh`: `task 0 cannot start in /: No such file or directory`. The directory is there, the shell is not. (`finalize` in `src/cmd.rs`)
4. On Linux, a directory whose name is not UTF-8 is passed on with replacement characters, so the job is `not started` when its turn comes. By reading only. (`queue` in `src/cmd.rs`, `to_string_lossy`)
5. `bad config: group NAME needs an integer limit` prints a name of any length: 3,053 bytes for one of 3,000. (`src/config.rs`)

## Acceptance criteria

- [ ] 1 and 2 say what to do, and a log is named only if it exists.
- [ ] 3 names `/bin/sh` if the directory is there. 4 is refused before anything is queued, exit 125. 5 is cut as a group name is elsewhere.
- [ ] A test for each that can be shown in one, and the docs that quote the lines agree.

## Notes

- Touches functions of several tickets, so it is best done last: `queue` (`2026-12-29-a-script-on-standard-input-never-runs.md`), `finalize` (`2026-12-29-a-full-disk-hides-the-result-of-a-job.md`), and `src/daemon.rs` near `lock` (`2026-12-29-other-users-can-get-into-the-queue.md`).

## Log

- 2026-12-29: filed from the bug hunt before the first release (`docs/research/2026-12-29-bug-hunt-before-the-first-release.md`).
