---
title: Keep a daemon whose folder was moved from writing into another queue
status: review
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

- [ ] After the steps above the second job runs once. No command makes the daemon's folder again while a daemon that was started for this path still lives and is known (launchd, or `/proc` on Linux).
- [ ] With a `QRUN_HOME` that is a link and is turned to another folder, neither daemon writes into the folder of the other.
- [ ] If a person makes the folder again by hand, the old daemon does not save its queue there either, or the docs name this as the case that is left, and the log says what the guard would cost.
- [ ] Tests for the first two. `docs/features/daemon.md` says what happens to the queue when the folder is moved.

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
