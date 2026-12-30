---
title: Keep a daemon whose folder was moved from writing into another queue
status: done
milestone: 3. Released
priority: P2
area: daemon
created: 2026-12-29
raised-by: agent
owner: loop-implementer
branch: 2026-12-29-daemon-writes-into-a-folder-that-took-its-place
rejections: 0
blocked-by: 2026-12-27-lock-file-deleted-while-in-use.md
---

## Problem

A daemon opens `state.json`, `task_logs/` and `jobs/` by path for as long as it lives. If its folder is moved and there is a folder at that path again, it writes into that one.

**A job runs twice** (3 of 3 by the hunter, and once more for this ticket, macOS), with a `QRUN_HOME` of your own in `$Q`:

1. `qrun submit -- sleep 14`, then `qrun submit -- sh -c 'date >>/tmp/starts'`; `mv $Q $Q-old`.
2. `qrun submit -- true` ends with exit 2 and `process N still runs as the daemon, but cannot be reached`, as documented. But it has made `$Q/daemon` again.
3. When the `sleep` ends, the old daemon saves its whole queue there and dies.
4. `qrun status` in `$Q` runs the second job, and `QRUN_HOME=$Q-old qrun status` runs it again: `/tmp/starts` has two lines.

**A queue is lost and a result is wrong** (1 of 1). `QRUN_HOME` is a link; jobs are queued; the link is turned to another folder and jobs are queued there. The first daemon overwrites the queue of the second. After the second one was killed,
its waiting job was gone without a word, and `wait` for its killed job printed `ok (exit 0)`, the result of a job of the first.

P2 and not P1: the effect is the worst there is, but it takes a folder that is moved, or a link that is turned, while its daemon lives.

## Acceptance criteria

- [x] After the steps above the second job runs once. No command makes the daemon's folder again while a daemon that was started for this path still lives and is known (launchd, or `/proc` on Linux).
- [x] With a `QRUN_HOME` that is a link and is turned to another folder, neither daemon writes into the folder of the other.
- [x] If a person makes the folder again by hand, the old daemon does not save its queue there either, or the docs name this as the case that is left, and the log says what the guard would cost.
- [x] Tests for the first two. `docs/features/daemon.md` says what happens to the queue when the folder is moved.

## Notes

- Places in `src/daemon.rs`: `settings` and `run` take each path from `config::daemon_dir()`; `start` makes the folder. **`lock` makes it too** since `2026-12-27-lock-file-deleted-while-in-use.md`, before anybody has asked for a living daemon. That is why
  this ticket waits for it.
- For the link: resolve the path once when the daemon starts, for all its files. The launchd label is made from the resolved path already.
- `idle` compares the daemon's own lock file with the one at the path; the same look before a save would cover the third criterion, but pueue does the saving.
- Same functions as `2026-12-29-other-users-can-get-into-the-queue.md` (`lock`, `start`) and `2026-12-29-an-empty-secret-closes-the-queue-for-good.md` (`run`): one after the other.

## Log

- 2026-12-29: filed from the bug hunt before the first release (`docs/research/2026-12-29-bug-hunt-before-the-first-release.md`).
- 2026-12-30 (implementer, paused on the human's word; work in progress, **not ready for review**).
  - **On main 6960b87 both trials still happen** (macOS, once each): `starts` had 2 lines, and `state.json` of the second folder held only the jobs of the first.
  - **Built.** The daemon makes its folder, without links, its working directory (`config::enter`) and names every file from there (`./state.json`), pueue too. So
    it cannot write into a folder that takes the place of its own, also not into one made by hand (third criterion, no guard in pueue needed). A job records itself
    by the usual path, and after a move by `/.vol/DEV/INO` (macOS) or `/proc/N/cwd` (Linux). `check_gone` in `src/daemon.rs`: no command makes the folder, or `QRUN_HOME` with the lock file, while the
    daemon for that path lives; it waits 10 s, also for the folder to come back. The line then says where the folder is now and the ways out (`moved_away`). `QRUN_HOME` goes to the daemon
    without links, and on Linux also `QRUN_DAEMON_DIR` (`src/lost.rs`), so that `/proc` does not take the daemon of a turned link for that of the other folder.
    `waits/`, `waited/` and `projects/` are made with `create_dir`, not `create_dir_all`.
  - **Seen by hand, macOS only, once each, debug build:** both trials of the ticket are right (the second job ran once; each folder kept its own queue); moved and moved back under a `run`; idle end
    in the moved folder; daemon killed with -9 there; folder made again by hand (stays empty); short link to a long path; a daemon of main under the new commands and the other way round, moved
    and with a turned link. A disk image detached by force and attached again: on main the daemon has to be ended with the `kill` of the line; now it ends when it cannot save, and the next command goes on. The job that ended while the image was
    away is then `killed (exit 137)`, where main gave its own result.
  - **Not proven:** the new tests `a_moved_queue_has_one_daemon_and_runs_its_jobs_once`, `a_queue_that_is_moved_back_goes_on`, `a_link_that_is_turned_leaves_each_queue_its_own_daemon`, two unit tests, and the
    changed `a_daemon_whose_directory_was_moved_does_not_end_under_its_job` have no result: their first run was stopped. No full suite, no clippy, nothing on Linux, no time measured. So no criterion is ticked.
  - **Next:** 1. Run the new tests, and show that they fail without the change. 2. The Linux test `a_daemon_whose_directory_is_gone_gets_no_second_one` has to expect the new line for `moved`. 3. After the exit code branch has landed: rebase, `Error::DAEMON`
    is a kind there (`moved_away`), and the new tests write 2 where it has to be 125. 4. Docs: the decision record `docs/decisions/2026-12-30-a-daemon-stays-in-its-own-folder.md`, which a comment in `src/daemon.rs` names already and which
    does not exist yet; `docs/features/daemon.md` ("How it is launched", "After an upgrade", "Errors", the test lists); `QRUN_DAEMON_DIR` in `docs/architecture.md`, "Two versions at once". 5. Try a home folder that is a link (container). 6. Measure an ordinary
    command and a first start, which asks launchd some more times. 7. Clippy, fmt, the full suite on both systems.
  - **An accident:** at 11:35 the clean-up of a trial script of mine ran `launchctl bootout gui/UID/$L` with an empty `$L` and ended the human's whole login session. The rule against it is in `.loop/local.md` on main.
- 2026-12-30 (implementer, second session; **ready for review**). Branch on main 7b3d543.
  - **The design holds, with four changes.** A job took the old path whenever a `jobs/` was there, also that of another queue: now only if it is the daemon's own folder (`-ef`). A `run` whose
    `QRUN_HOME` is away makes no `logs/` at the old path, which would be in the way of moving it back (`new_log_file` in `src/cmd.rs`). `Error::DAEMON` and 125 as on main. The Linux tests expect the new line and
    the new working directory. Docs and the decision record `2026-12-30-a-daemon-stays-in-its-own-folder.md` are written.
  - **Existing tests that changed their expectation**, each because of the change: `the_daemon_to_end_by_hand_is_named` (a daemon that ends does not remove the socket of another one any more, so the test does it),
    `each_home_has_its_own_daemon` (working directory was `/`), `a_second_daemon_gives_up` and `a_queue_file_that_cannot_be_read_is_kept_and_named_once` (the daemon names files without links; on macOS `/private/var/...`).
  - **New tests fail without the change**: with `src/` of main on macOS the three new ones and `a_daemon_whose_directory_was_moved_does_not_end_under_its_job` failed, 4 of 4 (23 s).
  - **By hand, debug builds, macOS and Linux (qrun-linux, with systemd and without)**: both trials of the ticket: `starts` has 1 line, each folder keeps its own queue, also after a kill -9 of the second daemon on it. Another queue put in the place of the moved one: refused, stays as it
    was. A `run` whose folder is away at the end of its job, then moved back: its own result, exit 0. A relative `QRUN_HOME`, one that is a link, and `pwd` and a relative file in a job: as before. A daemon of main with these commands and
    the other way round, moved: each job ran once; the queue of a daemon of main is taken over. A home folder that is a link, moved and turned: in a container (Ubuntu 24.04), right.
  - **What is left**, all in the docs: with a daemon of main, a turned link still loses the queue of the second folder (seen on macOS). A disk image detached by force (macOS, new and main, once each): if a command is used while it is away, a daemon starts under
    the mount point and has to be ended with the `kill` of the line once the disk is back; on main the old daemon needs the same `kill`.
  - **Time**, debug builds, median: `qrun status` macOS 33 ms (main 35), n 40, load 39; Linux 6 ms (5), n 40, load 4. `submit` 154 (149) and 14 (16), n 25. First start 135 (106) and 50 (49), n 6.
  - **Checks.** `cargo build`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check`: pass. `scripts/q run -g qrun-mac -- gtimeout 600 cargo test`: exit 0, ran 3m24s, no wait (after it only a test for Linux was changed). Linux `timeout 600 cargo test`: exit 0, ran 2m00s, no wait.
    Before that: the first run on macOS (1m51s) failed in three of the tests above, and the second on Linux (1m48s) in `each_home_has_its_own_daemon`; the first on Linux (7 s) stopped at `._` files that my copy with `tar` had made in `docs/`.
- 2026-12-30 (implementer): the three changes of the review. A link turned under a `run`, tried by hand on macOS, three times (the other folder empty, with a queue, with a task of the same number): `task 1 is gone (cancelled or already removed?)`,
  exit 125; `wait 1` with the first folder then gave the job's own result (exit 3), and the job ran once. In the docs now. The test `a_queue_that_is_moved_back_goes_on` ends its daemon also if the folder cannot be moved back.
- 2026-12-30 (merger): closed. The review approved 61839af. A daemon works in its own folder and names its files from there, so a moved folder or a turned link no longer lets it write into another queue. The checks of the merged head are in the commit after this one.
- 2026-12-30 (merger): checks of 2fcea9a. macOS: `cargo build` exit 0, 2.3 s; `cargo clippy --all-targets -- -D warnings` exit 0, 2.6 s; `cargo fmt --check` exit 0, 0.3 s; `scripts/q run -g qrun-mac -- gtimeout 600 cargo test --no-fail-fast` exit 0, 506 passed, 0 failed, ran 2m17s, waited 1m08s. Linux (qrun-linux, through the queue): clippy exit 0, 26 s; `timeout 600 cargo test --no-fail-fast` exit 0, 511 passed, 0 failed, 129 s; the whole job ran 2m35s, waited 47s.
