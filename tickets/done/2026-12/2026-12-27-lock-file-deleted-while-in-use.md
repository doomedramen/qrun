---
title: Keep two commands apart also when the lock file is deleted while one of them uses it
status: done
milestone: 3. Released
priority: P3
area: daemon
created: 2026-12-27
raised-by: agent
owner: loop-implementer
branch: 2026-12-27-lock-file-deleted-while-in-use
rejections: 0
---

## Problem

The lock that keeps commands apart is `~/.cache/qrun/lock`. If the cache is cleared while a command holds the lock or waits for it, the next command makes a
new file and locks that. Both then queue at once: the same command runs twice, or two jobs get the same id, and one `run` says `task 74 is
gone`, exit 125, although its job ran. `docs/architecture.md` ("Task identity") promises that an id never comes to mean another task, also after the cache was
cleared. `lock` in `src/daemon.rs` does not check that the file it has locked is still the one at the path.

To see it, with a `QRUN_HOME` of your own and its daemon running:

1. `kill -STOP` the daemon (its id is in `daemon/pueue.pid`).
2. `qrun submit -- sh -c 'echo x >>/tmp/n' &`, and 0.3 s later `rm "$QRUN_HOME/lock"`.
3. The same `submit` again, in the background; `kill -CONT` the daemon within 4 s.

`/tmp/n` has two lines: 5 of 5 rounds, and 0 of 5 without the `rm`. With two different commands both got the same id in 8 of 25 rounds.

P3 because the lock is normally held for a fraction of a second, so a cleared cache hardly ever meets it. If it is to be done, then best before the first
release: later an older and a newer qrun have to agree on the lock.

## Acceptance criteria

- [x] The steps above give one job, and two different commands get two ids, both for a command that waits for the lock when the file is deleted and for one that
      holds it.
- [x] A test shows both cases and fails without the change.
- [x] A daemon that ends itself when idle still keeps commands out (`a_daemon_that_ends_itself_keeps_the_commands_out`).
- [x] An installed qrun from before the change and the new one still keep each other out ("Two versions at once" in `docs/architecture.md`), or the log says why
      this is no longer needed before the first release.
- [x] The docs that name the lock file say what is true after it.

## Notes

- `docs/research/2026-12-27-where-two-jobs-still-overlap.md`, part 2.
- To look at the file again once it is locked, and to open it anew if the path names another one, covers only the command that waits. For the one that
  holds it, the lock has to lie where no cache is cleared, such as the daemon's directory. Not tried.
- `identity` in `src/daemon.rs` compares two files already.
- The release does not have to wait for this. Afterwards a lock in another place is still possible if a newer command takes the old lock too, always in the same order: 0.2.0 knows only
  `lock` in the cache (`docs/research/2026-12-27-what-0-2-0-fixes-for-good.md`, part 4). Not tried.

## Log

- 2026-12-27: filed by the research turn on races and identity.
- 2026-12-27: note on a change after the release added by the research turn on the pueue boundary.
- 2026-12-29: done. Whoever takes the lock file in the cache now also locks the daemon's directory itself, always in that order (`lock` and `try_lock` in `src/daemon.rs`;
  [decision](../../../docs/decisions/2026-12-29-commands-lock-the-daemons-directory-too.md)). No new file, so a sandbox that forbids to create one there is not in the way.
  - **By hand**, macOS, with the steps of the ticket, a debug build of the new one and a copy of the installed 0.2.0, each pair in a `QRUN_HOME` of its own. Rounds in which a job ran twice (same command) or two jobs got one id
    (different commands):

    | First, then second | Lock file | Same command | Different commands |
    |---|---|---|---|
    | 0.2.0, 0.2.0 | deleted | 5 of 5 | 22 of 25 |
    | new, new | deleted | 0 of 5 | 0 of 25 |
    | 0.2.0, new | there | 0 of 5 | 0 of 10 |
    | new, 0.2.0 | there | 0 of 5 | 0 of 10 |
    | 0.2.0, new | deleted | 5 of 5 | - |
    | new, 0.2.0 | deleted | 5 of 5 | - |

    So the two versions keep each other out as before. **What stays open:** with 0.2.0 on one side and the file deleted at that moment, both get in. 0.2.0 knows only the file, so this ends with the upgrade.
  - **Tests**: `a_lock_file_deleted_while_it_is_held_lets_no_second_command_in` and `a_lock_file_deleted_while_a_command_waits_for_it_lets_no_second_command_in`, each with the same and with different
    commands. With the old `src/daemon.rs` both fail in both forms (`left: 2, right: 1`; `it got in`). In the second one a pause of 0.5 s lets the command reach the lock; if it is too short the test shows less and does not fail.
    `a_daemon_that_ends_itself_keeps_the_commands_out` now holds the two locks in turns, and fails if the daemon leaves out the second one.
    New: `a_daemon_directory_that_cannot_be_listed_keeps_nobody_from_the_queue`.
  - **Sandbox by hand** (`sandbox-exec`): with the daemon's directory closed for writing, `wait` (exit 3 of the job), `cancel` (0) and `run` (refused, 2) end as with 0.2.0, and so does a `run` that may not create the directory.
  - **A changed check**: the four `config_..._is_one_line` tests took a missing `daemon` directory as the sign that no daemon was started. A command now creates it to lock it, before it reads the config. They now ask that nothing
    is in it, and fail when a daemon is started before the config is read (tried).
  - **Rebased** onto `main` after the merge of `2026-12-29-saved-logs-can-be-read-by-other-users`, which renamed `create_dir`.
  - **Checks on `611031d`**: `cargo build`, `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check` are clean. `scripts/q run -g qrun-mac -- gtimeout 600 cargo test`: job 1366, exit 0, 271 integration tests.
    Linux, the same with clippy first, group `qrun-linux`: job 1367, exit 0, 276 integration tests. The groups in place of `heavy` were the orchestrator's word. Only this log came after that.
  - **Runs that failed before**: 1351 (macOS) and 1352 (Linux), the four config tests above. 1356 (Linux), two tests at their time limits while the machine was busy; to rule out a deadlock the nested one was repeated: on the busy machine
    3 of 25 failed with the change and 1 of 25 without, and in turns with a limit of 60 s 0 of 20 each, 4.45 s and 4.49 s on average. Filed as `2026-12-29-two-linux-tests-fail-on-a-busy-machine.md`. 1365 (Linux),
    `a_log_is_never_held_in_memory`, known in `2026-12-29-memory-test-measures-the-test-program.md`. The repeats on the busy machine held the Linux group for 8 min 51 s, more than the 5 minutes allowed.
  - **For `2026-12-29-a-command-waits-for-the-lock-without-a-word.md`**: `lock` now has two places where it can wait, one after the other.
- 2026-12-29: review: approve with changes, two wordings in the docs and no code. Both done: the row of `lock` in `docs/architecture.md`, and what a bad config leaves behind in `docs/features/groups.md`. `cargo test --test docs`: 5 passed.
- 2026-12-29: closed by the merger. Merged: commands lock the daemon's directory too, so that a deleted lock file no longer lets two in. Review: approve with changes, the changes made. Evidence on the stack (c6b675c): `cargo build`, `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check` exit 0; Mac task 1368 (group `qrun-mac`) and Linux task 1369 (group `qrun-linux`, clippy first), `cargo test`, both exit 0.
