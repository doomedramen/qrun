---
title: Let five rare errors name what is wrong and what to do
status: done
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

- [x] 1 and 2 say what to do, and a log is named only if it exists.
- [x] 3 names `/bin/sh` if the directory is there. 4 is refused before anything is queued, exit 125. 5 is cut as a group name is elsewhere.
- [x] A test for each that can be shown in one, and the docs that quote the lines agree.

## Notes

- Touches functions of several tickets, so it is best done last: `queue` (`2026-12-29-a-script-on-standard-input-never-runs.md`), `finalize` (`2026-12-29-a-full-disk-hides-the-result-of-a-job.md`), and `src/daemon.rs` near `lock` (`2026-12-29-other-users-can-get-into-the-queue.md`).

## Log

- 2026-12-29: filed from the bug hunt before the first release (`docs/research/2026-12-29-bug-hunt-before-the-first-release.md`).
- 2026-12-30: done. All five points still held on `main`. Each was made real, and each cure was tried as the line gives it:
  1. APFS image from `hdiutil attach`: `... (Bootstrap failed: 5: Input/output error), because the disk that holds PATH ignores who owns a file; set QRUN_HOME to a
     folder on the startup disk`. With such a `QRUN_HOME` the job ran. ExFAT is refused too. From an HFS+ image that ignores owners launchd takes the
     daemon, so the line does not blame such a disk.
  2. `docker run -u 1234 alpine`: `...; give this user access, or set QRUN_HOME to a folder where it can write: that is a queue of its own`. With it the job ran. With
     `-e HOME=/root` the next command ended with `bad config: cannot read /root/...`, so the line then names `QRUN_CONFIG` too, and with both the job ran. It
     stands wherever a file of the queue is closed to the user, also behind `cannot connect to`, but not where a sandbox is to blame.
     The log is left out of every such line if there is none.
  3. A container with an empty `/bin` but for `qrun`: `qrun: task 0 cannot start /bin/sh in /: No such file or directory; install a shell there, qrun starts every job
     with it`. The cure was not tried: a safety check refused the trial that took `/bin/sh` away and put it back.
  4. On Linux, before the change: queued, then `not started`. Now `bad directory`, exit 125, with the folder behind a link. After the renaming the job ran.
  5. Cut to 60 characters. A line break in the name is a space now, as in every other place that shows a group, and not `, `.
- 2026-12-30: evidence. With `src` of `main`, `a_disk_that_ignores_owners_is_named`, `a_closed_home_folder_is_a_daemon_that_cannot_be_reached`,
  `a_daemon_that_cannot_be_started_is_one_line` and `a_file_that_is_closed_to_everybody_is_no_sandbox` fail; with only its lines put back also
  `a_missing_shell_is_not_a_missing_directory`, `errors_are_one_line` and, on Linux, `a_directory_that_is_not_utf_8_is_refused_before_anything_is_queued`.
  Checks for the three tickets of this branch together, on the final code: `scripts/q run -g qrun-mac -- gtimeout 600 cargo test` on macOS, exit 0, ran 1m48s
  (299 tests in `tests/integration.rs`, 185 in `src`); `cargo build`, `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check` pass, a few seconds each.
  On Linux (static build on `qrun-linux`) the tests of the changed lines only, 13 in all, ran 2 s: pass. The full suite was not run there.
- 2026-12-30: after the review, rebased onto `main`. With the directory and `/bin/sh` both there, the line blames the directory again: a private `/tmp`, or a folder deleted and
  made again, is the likelier reason. The line for a job of another container has a reason of its own, so `cannot_start` leaves it as it is. `cargo test --lib`, the integration
  tests of the changed lines, `--test docs`, clippy and fmt pass on macOS. No full suite after the rebase: the merger runs it.
- 2026-12-31: closed by the merger. Five rare errors name what is wrong and what to do, errors about a job that may still show up name `status --json`, and `--help` says what `ID`, `CMD` and `--json` are. The checks of the stack are in the log of the first ticket closed today, and here: 1e0c3b9, macOS 539 and Linux 547 passed, 0 failed. Review: approved.
