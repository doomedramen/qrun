---
title: Do not let status --watch call the queue empty while a daemon it cannot reach runs a job
status: done
milestone: 3. Released
priority: P3
area: cli
created: 2026-12-27
raised-by: agent
owner: loop-implementer
branch: 2026-12-27-watch-calls-a-lost-daemon-an-empty-queue
rejections: 0
---

## Problem

`status --watch` shows `qrun: queue empty (no daemon)` whenever nothing listens on the socket (`table` in `src/watch.rs`). If the daemon's folder was moved or deleted while it runs, that is wrong: its job
goes on. `qrun status` says so at the same moment and names the process, exit 2. `docs/features/status.md`, "Watching", has the line only for "without a daemon".

To see it, with a `QRUN_HOME` of your own: `qrun submit -- sleep 25`, 1.5 s later `mv "$QRUN_HOME/daemon" "$QRUN_HOME/moved"`, then `qrun status --watch` in a terminal, and `qrun status`.

The release does not have to wait for this: it takes a folder that was moved, and only a person who watches is misled.

## Acceptance criteria

- [x] In that case the watch does not say that the queue is empty. It still starts no daemon, takes no lock and writes no file.
- [x] Without any daemon the line is as documented.
- [x] A test shows the first and fails without the change, and `docs/features/status.md` says what is shown.

## Notes

- `docs/research/2026-12-27-what-0-2-0-fixes-for-good.md`, part 5. launchd knows the process on macOS, `src/lost.rs` finds it on Linux.

## Log

- 2026-12-27: filed by the research turn on the pueue boundary.
- 2026-12-29: implemented. When nothing listens, the watch looks for the daemon's process (`launch::running`: launchd on macOS, `/proc` on Linux) and shows
  `qrun: the daemon runs (process 123), but cannot be reached; see qrun status`. That fits into 80 columns, where the line of `status` would lose its end. The directory may be gone
  (`lost::canonical`, `lost::sees`). An answer counts for 10 seconds, or until that process has ended or a daemon has answered. (The first version searched in a thread and held up
  a drawing for a second at most; see the review below.) Decision: `docs/decisions/2026-12-29-a-watch-names-a-daemon-it-cannot-reach.md`.
  - `a_watch_does_not_call_the_queue_of_a_lost_daemon_empty` (directory moved, deleted, emptied; a watch begun before and one begun after; no file written; the commands' lock is held by
    the test meanwhile; the documented line once the daemon has ended). With `src/watch.rs` of main it fails in all three cases with `qrun: queue empty (no daemon)`.
  - macOS: `scripts/q run -g qrun-mac -- gtimeout 600 cargo test`: exit 0, 269 integration tests passed. `cargo clippy --all-targets -- -D warnings` and
    `cargo fmt --check`: clean.
  - Linux (`qrun-linux`), through `scripts/q run -g qrun-linux`: clippy clean (run outside the queue), `cargo test --lib` 139 passed, and the 16 integration tests on the watch and on lost daemons passed,
    with a systemd user manager and without one. The full suite was not run there.
- 2026-12-29: review: approved with changes. The thread had two faults: an answer that came after the wait of a second stayed in the channel and could name a process that had ended,
  and if a later search hung, `queue empty (no daemon)` stayed for good. The search is now made without a thread (`lost` in `src/watch.rs`), as the reviewer proposed, and the
  decision record says what that costs. The full suite on the Mac and the runs on Linux above are of the version with the thread.
  - Rebased onto `2026-12-27-status-prints-codes-of-a-command-raw` (e1412f0), which is to land first.
  - macOS, after the rebase: `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check` clean, `cargo test --lib -- watch:: lost::` 8 passed,
    `cargo test --test integration -- a_watch an_error_ends whose_directory a_running_daemon_is the_daemon_to_end` 15 passed, `cargo test --test docs` 5 passed.
- 2026-12-29: closed by the merger. Merged: `status --watch` names a daemon that runs and cannot be reached. Review: approve with changes, the changes made. Evidence on the stack (c6b675c): `cargo build`, `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check` exit 0; Mac task 1368 (group `qrun-mac`) and Linux task 1369 (group `qrun-linux`, clippy first), `cargo test`, both exit 0.
