---
title: Make a new shared_secret when the old one is empty, and say what to do when it is missing
status: done
milestone: 3. Released
priority: P2
area: daemon
created: 2026-12-29
raised-by: agent
owner: loop-implementer
branch: 2026-12-29-an-empty-secret-closes-the-queue-for-good
rejections: 0
---

## Problem

If the disk is nearly full when qrun is used for the first time, `daemon/shared_secret` can be left with 0 bytes. From then on every command ends after 10 seconds with exit 2, also when there is room again and after a restart of the daemon:

`qrun: the daemon is not available: no answer in 10s from process N: I/O error while reading request size header:, failed to fill whole buffer, log ...`

Nothing says what to do. The cure is to stop the daemon and delete the file. pueue makes it only if it is missing (`init_shared_secret` in `pueue-lib`), and does not remove it when the write fails.

To see it: stop the daemon of a `QRUN_HOME` of your own, `: >"$QRUN_HOME/daemon/shared_secret"`, `qrun run -- echo hi`. Repeated for this ticket, 1 of 1. That a full disk leaves the file empty was shown with a library that plays one, not with a real one.
A power cut soon after the first start could do it too (by reading only).

A **missing** file is a smaller case of the same: if it is deleted while the daemon lives, the line names the file but not the `kill` that `docs/features/daemon.md`, "Errors", promises for deleted files, and the daemon never ends when idle, because it asks
itself through that file.

## Acceptance criteria

- [x] A daemon that starts and finds `shared_secret` empty has a new one made. The test with an empty file fails without the change.
- [x] If the file is missing while a daemon lives, the line says how to end that daemon, as for a missing socket (`unreachable` in `src/daemon.rs`), and a test shows it.
- [x] `docs/features/daemon.md` says both.

## Notes

- `run`, after `lifetime_lock` and before pueue starts; `launch_and_wait` for the second. Both in `src/daemon.rs`.
- Same functions as `2026-12-29-daemon-writes-into-a-folder-that-took-its-place.md` (`run`) and `2026-12-29-a-daemon-killed-while-it-starts-is-not-started-again.md` (`launch_and_wait`).

## Log

- 2026-12-29: filed from the bug hunt before the first release (`docs/research/2026-12-29-bug-hunt-before-the-first-release.md`).
- 2026-12-29: implemented (macOS).
  - `make_secret` in `src/daemon.rs`, called in `run` under the lifetime lock and before the first thread: a `shared_secret` below 512 bytes is deleted if
    it is an ordinary file of the user, and pueue's `init_shared_secret` makes a new one under umask 077 (pueue asks for 0640). A failed write leaves no file.
  - `launch_and_wait`: a missing or empty secret under a living daemon gives the line of `unreachable`. A daemon of an older qrun that hangs with an
    empty secret is named too, and the next one replaces the file.
  - A secret cut short but not empty: pueue reads it, both sides agree, and everything works, but it is weaker. Replaced too
    ([decision](../../docs/decisions/2026-12-29-a-secret-that-is-cut-short-is-replaced.md)).
  - Certificate and key of pueue: tried with a `QRUN_HOME` of its own, both files empty and then the key missing: `qrun run -- echo` exit 0 each time.
    qrun's daemon listens on a Unix socket and does not read them. No ticket.
  - `cargo test --test integration -- secret a_command_leaves_the_log`: passes. With `src/daemon.rs` of `main` all four fail; the one with the empty file with
    `no answer in 10s ... failed to fill whole buffer`. Each of these changes makes a test fail: the umask not put back, the
    rest of a failed write kept, a link followed.
  - The full disk is played by a limit on the size of files (100 of 512 bytes get written). A real full disk was not tried, nor was Linux.
- 2026-12-29: `scripts/q run -g qrun-mac -- gtimeout 600 cargo test` on macOS: exit 0, 5m10s, 281 of 281 in `tests/integration.rs`, 166 of 166 in the library.
  `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check`: clean.
- 2026-12-29: review: approved. A real full tmpfs, 0 to 10 free pages: the first start failed 9 of 9, and with room again the next command gave exit 0 without help 9 of 9; six clients at once on an empty secret: 0 failures of 108 on both systems. Filed `2026-12-29-a-first-start-on-a-full-disk-does-not-say-why.md`. The sentence the review wanted in `docs/features/daemon.md` (the line says only `it ended at once (exit status: 125)`) is not written: it holds for a detached daemon, but on macOS the line is `no answer in 10s: cannot connect to ...` (tried 1 of 1 with a log that keeps nothing).
- 2026-12-29: `docs/features/daemon.md` now says what the line is on a disk that is too full for `daemon.log`, for a detached daemon and for macOS, in a wording agreed with the coordinator.
- 2026-12-29, closed by the merger: an empty or cut short secret is replaced, and a daemon without one is named. Review: approved. On top of the stack of four branches: `cargo build`, `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check` exit 0; `gtimeout 600 cargo test --no-fail-fast` on macOS 481 passed, 0 failed (task 1452); `timeout 600 cargo test --no-fail-fast` on Linux 488 passed, 0 failed, clippy exit 0 (task 1453).
