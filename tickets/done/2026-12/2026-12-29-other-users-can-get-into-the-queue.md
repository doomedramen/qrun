---
title: Use no folder of another user, and let no other user hold the lock
status: done
milestone: 3. Released
priority: P2
area: daemon
created: 2026-12-29
raised-by: agent
owner: loop-implementer
branch: 2026-12-29-other-users-can-get-into-the-queue
rejections: 0
blocked-by: 2026-12-27-lock-file-deleted-while-in-use.md
---

## Problem

Two ways for another user of the machine, both tried in a container with two ordinary users.

**They can run commands as you.** `docs/using.md` recommends `QRUN_HOME` "to keep a trial apart", so people name something in `/tmp`. If somebody else has made `/tmp/q/daemon` first, qrun uses it without a look at its owner, starts the daemon as you
on the queue file that lies there, and runs the jobs in it. They can also read the environment of your unfinished jobs in `state.json`. 3 of 3, exit 0, no warning. Not affected: the default folders in a home of your own.

**They can stop your queue without a word.** `flock -x /home/you/.cache/qrun/lock sleep 60` needs only the right to read. `~/.cache/qrun` is made with mode 0755 and `lock` with 0644, and `run`, `submit` and `cancel` then hang and print nothing. 3 of 3. It
takes a home folder that others may enter.

## Acceptance criteria

- [x] If `QRUN_HOME`, the daemon's folder or the cache folder exists and belongs neither to the caller nor to root, a command that needs it ends with one line that names the folder and its owner, exit 2, and touches nothing in it.
- [x] What that means for root in a container on a folder of the host that belongs to an ordinary user is tried and written down, with the way out. qrun knows daemons in containers that share a folder (`docs/features/daemon.md`).
- [x] `lock` is made with mode 0600, and an existing `lock` that belongs to the caller gets that mode. Another user can then not lock it.
- [x] A folder `~/.cache/qrun` that qrun makes has mode 0700. One that is there keeps its mode, as decided for `logs/` (`2026-12-29-saved-logs-can-be-read-by-other-users.md`, log).
- [x] Tests for the modes, and for the choice by owner in a function of its own. By hand in a container: both attacks above.
- [x] `docs/using.md` says that `QRUN_HOME` belongs in a folder that only you can write to; `docs/features/daemon.md`, "Errors", has the line.

## Notes

- `open_lock` and `create_private_dir` in `src/daemon.rs`. `2026-12-27-lock-file-deleted-while-in-use.md` does not change this (its review, 2026-12-29): the file in the cache is still locked first and without a limit. This ticket builds on that branch.
- It is best done before the first release: later, the folders of users are there already.
- How long a command waits for the lock and what it says then is `2026-12-29-a-command-waits-for-the-lock-without-a-word.md`.
- Same functions as `2026-12-29-daemon-writes-into-a-folder-that-took-its-place.md`: one after the other.

## Log

- 2026-12-29: filed from the bug hunt before the first release (`docs/research/2026-12-29-bug-hunt-before-the-first-release.md`).
- 2026-12-29, implementer. Built on `2026-12-29-a-slow-start-of-any-program-silences-the-daemon` (4b7dddb), later rebased onto `main` (ce47b2c), where that has landed.
  - `src/owner.rs` (new) asks for the owner of the cache folder and of the daemon's: `main` at the start of every command but `instructions`, `check_lock`, `reach` (each connection), and
    `qrun daemon` after it has made its folder. A link counts with its own owner too. `open_lock` makes `lock` with 0600 and changes the mode of an older one on the open file;
    `create_private_dir` makes the cache folder with 0700 whoever needs it first (also `status`, for `status-last`).
    What is closed, what stays open and why: [decision](../../docs/decisions/2026-12-29-no-folder-of-another-user.md).
  - **Both attacks**, in `ubuntu:24.04` with the users alice (1000) and bob (1001), before and after (`docker run --rm`, OrbStack):
    - bob's queue file in `/tmp/q/daemon`, then alice's `QRUN_HOME=/tmp/q qrun status`. Before: exit 0, and `id` in bob's job said `uid=1000(alice)`. After:
      `qrun: cannot use /tmp/q: it belongs to user 1001, not to you (user 1000), ...`, exit 2, the job did not run, no file more in the folder.
    - bob's `flock -x /home/alice/.cache/qrun/lock sleep 15`, then alice's `timeout 5 qrun run -- echo hello`. Before: folder 0755, file 0644, exit 124 without a word. After: 0700 and 0600,
      `flock: cannot open lock file ...: Permission denied`, and `hello`, exit 0.
  - **Who could be locked out**, same image, old and new version:
    - Root in a folder of user 1000: worked before, now exit 2. Both ways out work: `QRUN_HOME=/q/root` (a new folder inside), and qrun as user 1000 in the same folder. Root with a daemon of user 1000
      already running there: exit 2 too. Where root has used the folder with the old version, qrun as user 1000 gives `cannot lock ... Permission denied`, so only a new folder is left.
    - `unshare -r` as bob, alice's folder shows as 65534: worked before, now exit 2; a new folder inside works. The same for a folder of real root. `unshare -U` without a map: goes on working.
      This stands in for a container with user namespaces; the Docker here has none set up.
    - Go on working: root's folder with mode 0777 for user 1000, root with `HOME=/home/ubuntu` (uses `/root`, with the line about the other home).
    - A folder of the Mac in a container of OrbStack: `stat` shows it as 0 for root and as 1000 for user 1000, so nobody is refused.
    - macOS, an image attached with `hdiutil attach -owners off`: folders look like the caller's, so the check refuses nobody, but launchd does (`Bootstrap failed: 5`), also with the
      version from `main`. With `-owners on` it works. That is known, point 1 of `2026-12-29-error-lines-that-do-not-name-the-cure.md`. `QRUN_HOME=/private/var/networkd` (user 24): the line, exit 2.
    - Not tried: Docker Desktop, NFS (root squash, owners that are not translated), root on a macOS volume that ignores owners. The decision says what to expect.
  - **Links and swaps**: bob's link to alice's own folder is refused, also written with a `/` at its end; alice's own link works. bob moves the folder away under a waiting `run` (`/tmp` with mode 0777) and puts his own
    there: exit 2, nothing written into his; before, the old version made `lock` in it. bob's `daemon/` in alice's folder of mode 0777: exit 2, nothing in it.
  - **Two versions**: 15 runs of the old and 15 of the new at once, with an old `lock` of mode 0644 and no daemon: 30 ok, 30 ids, no overlap, one daemon. With the file held as the old one
    holds it, the new one waits, and the file keeps its inode (0644 to 0600).
  - **Time** of `status --json`, 600 times each in turn on a busy machine, debug builds: median 8.4 ms before, 8.6 ms after.
  - New tests, each shown to fail without the change. With the program of the base: `a_folder_of_another_user_is_not_used`, `a_new_qrun_home_and_the_lock_are_for_this_user_only`,
    `a_lock_that_is_held_gets_its_mode_and_stays_held`. With the change taken out of the source: `only_the_user_and_root_may_own_a_folder`, `a_folder_or_a_link_of_another_user_is_found`,
    `a_lock_is_for_this_user_only_and_stays_the_same_file`, `a_cache_folder_that_is_missing_is_made_for_this_user_only`. `the_refusal_is_one_line_...` tests a function that was not there. The integration tests
    also passed as root in a container.
  - Checks on the version rebased onto `main`: `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check` and `cargo test --no-run` on macOS: exit 0. Full suite on Linux (`scripts/q run -g qrun-linux`,
    task 1427): exit 0, 288 integration tests and 166 unit tests, 0 failed.
  - Full suite on macOS (`scripts/q run -g qrun-mac -- gtimeout 600 cargo test --no-fail-fast`, task 1429): exit 101, one of 281 integration tests failed, `the_leader_of_a_session_or_group_can_have_ended_before_the_job_is_ended`
    for `cancel`: two processes of the job were still there. This change does not touch that code. Alone it then passed 12 of 12. Filed as `2026-12-29-two-processes-of-a-cancelled-job-were-left-on-macos.md`.
  - The full suite on macOS a second time, same code (task 1430): exit 0, 281 integration tests and 171 unit tests, 0 failed.
- 2026-12-29, closed by the merger: qrun uses no folder of another user, and no other user can hold the lock. Review: approved. On top of the stack of four branches: `cargo build`, `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check` exit 0; `gtimeout 600 cargo test --no-fail-fast` on macOS 481 passed, 0 failed (task 1452); `timeout 600 cargo test --no-fail-fast` on Linux 488 passed, 0 failed, clippy exit 0 (task 1453).
