---
title: Delete only qrun's own files when old logs are pruned
status: done
milestone: 3. Released
priority: P1
area: logs
created: 2026-12-29
raised-by: agent
owner: loop-implementer
branch: 2026-12-29-pruning-deletes-files-that-qrun-did-not-write
rejections: 0
---

## Problem

Each time a job is collected, `prune_logs` in `src/cmd.rs` deletes every file directly in `$QRUN_HOME/logs` that is older than 7 days, whoever made it. Nothing is printed, and nothing brings the file back.
Whoever points `QRUN_HOME` at a folder that has a `logs/` already, such as a project, loses what is in it. Subfolders stay.

```
mkdir -p proj/logs; echo mine >proj/logs/notes.txt; touch -t 202612010000 proj/logs/notes.txt
QRUN_HOME=$PWD/proj qrun run -- true; ls proj/logs      # notes.txt is gone
```

Two hunters found it independently, 6 of 6, and it was repeated for this ticket. `docs/features/log.md`, "Pruning", speaks only of the saved log and its result. `docs/using.md` calls `QRUN_HOME` "one directory for everything" and recommends it.

P1, although no job is harmed: it destroys a user's files for good, the setting is one that the docs suggest, and the repair is small.

## Acceptance criteria

- [x] Only names that qrun gives are deleted: `YYYYMMDD-HHMMSS.UUUUUUZ-ID` with `log`, `json` or `part`, and the older form of the name if a decision still wants that pruned (look for it in `docs/decisions/`).
- [x] A test with old files of other names (`notes.txt`, `server-2026-01.log`, `fooZ-7.log`) finds them unchanged after a job, and an old log, result and `.part` of qrun gone. It fails without the change.
- [x] `saved_files` in `src/cmd.rs`, which takes any name that ends in `Z-NUMBER`, uses the same rule, so that a foreign file neither raises the next id nor is taken for a log.
- [x] `docs/features/log.md`, "Pruning", says it.

## Notes

- Same file as `2026-12-29-a-full-disk-hides-the-result-of-a-job.md` (`src/cmd.rs`), other functions.

## Log

- 2026-12-29: filed from the bug hunt before the first release (`docs/research/2026-12-29-bug-hunt-before-the-first-release.md`).
- 2026-12-29, implementer: `saved_id` in `src/cmd.rs` reads the id from a name and accepts it only if `log_name` gives the same name for that time and id, with `log`, `json` or `part`. `prune_logs` and
  `saved_files` both use it. `prune_logs` also asks `daemon::is_own_file`: a plain file of this user, looked at without following links.
  - **The older form** (`YYYYMMDD-HHMMSS-ID`) is no longer pruned. The decision on names in UTC wanted it, but nothing in such a name says that it is qrun's, and no release wrote it. New decision, to review:
    `2026-12-29-only-files-with-a-name-of-qrun-are-deleted.md`. From the time of agentq there is only this form, in `~/.cache/agentq/logs`, which qrun never prunes.
  - **Every other place that deletes something** (`rg 'remove_file|remove_dir|rename|set_len|truncate' src`, without the tests). Three go by less than the whole name. Two are repaired here:
    - Not repaired: `jobs::take_over`, at each start of a daemon, renames and deletes *every* folder in `$QRUN_HOME/daemon/jobs/`, with all that is in it, whoever made it. A repair was in 1bcc19e and is out again after the review (below).
      Ticket: `2026-12-29-foreign-folders-in-the-daemons-jobs-are-deleted.md`.
    - `deadlock::wait_of` deleted any unlocked file in `waits/` whose name begins with two numbers (`2026-12-notes.md`). Now only `JOB-TASK-PID`, and only a file of this user.
    - `waited::delete_all_but` (`waited/`, `projects/`) took `007` and `+9` for ids, and links. Now only the exact number, and only a file of this user.
  - The rest names its file itself and lists no folder, so it touches only qrun's own names; the owner is not asked there. `cmd`: `.part`, `.log` and `.json` of the task at hand (`save_output`, `save_result`, `result_without_log`, `stop`).
    `waited::forget`, `project::forget`: the file of one task. `deadlock::Wait`: its own. `results`: the reserve and the notes, `jobs::end_left` and `tidy`: records by number, all in the folder that this daemon made. `jobs`: `state.json.qrun`; an unreadable
    `state.json` is renamed, not deleted. `launch`: `launchd.plist`, `launchd.trial.plist`. `daemon`: `pueue.pid`; `daemon.lock` and a `daemon.log` over 1 MB are emptied. pueue itself: its socket, `pueue.pid`, and in `task_logs/` the output of
    a task by its id.
  - Evidence: `files_that_qrun_did_not_write_stay` fails if the name is not checked in `prune_logs` (`notes.txt` gone) and if the kind of file is not (the link gone); each tried alone.
    The four unit tests `only_a_name_that_qrun_gives_is_a_saved_file`, `a_file_of_another_user_is_not_our_own`, `a_wait_counts_only_while_its_process_holds_it` and
    `only_the_files_of_tasks_that_are_gone_are_deleted` fail with the checks weakened. That an old log, result and `.part` go (`saved_files_are_deleted_after_a_week`) also held before.
  - Not tested: pruning beside a file of another user (that needs root; only the check itself is tested). Not run on Linux; nothing in it depends on the system.
  - Checks on macOS: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo build`: exit 0. `scripts/q run -g qrun-mac -- gtimeout 600 cargo test`: exit 0, 440 passed, 0 failed, 4m39s. That was at 1bcc19e, before the review.
- 2026-12-29, review: approve with changes. The part about `daemon/jobs/` comes out before the merge, the rest is sound. `2026-12-29-hidden-proc-lets-a-cancelled-job-go-on` names that folder `BOOT.FAMILY.SPACE.PID` on Linux, and
  `is_name_of_a_daemon` took only three parts. Both merge cleanly, no test notices, and a new daemon then runs its job beside the living old one (the reviewer tried it).
- 2026-12-29, implementer: `src/jobs.rs` is as on `main` again. The foreign folder is out of `files_that_qrun_did_not_write_stay`; architecture and decision say that a new daemon takes every folder in `jobs/`. The entry above is corrected.
  On macOS, all exit 0: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`; the four unit tests above; `cargo test --test integration` with the five tests on pruning and saved results; `cargo test --test docs` (5). No full suite, as the review asked.
- 2026-12-29, closed by the merger: pruning deletes only files with a name that qrun gives. Review: approved with changes, made. On top of the stack of seven branches: `cargo build`, `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check` exit 0; `gtimeout 600 cargo test --no-fail-fast` on macOS 465 passed, 0 failed (task 1424); `timeout 600 cargo test --no-fail-fast` on Linux 467 passed, 0 failed, clippy exit 0 (task 1423).
