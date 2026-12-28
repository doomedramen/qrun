---
title: On Linux, let a wait that goes on through an upgrade start the daemon again
status: done
milestone: 3. Released
priority: P1
area: daemon
created: 2026-12-27
raised-by: agent
owner: loop-implementer
branch: 2026-12-27-a-wait-that-outlives-an-upgrade-on-linux
rejections: 0
---

## Problem

If the file `qrun` is replaced while a `run` or `wait` goes on, and the daemon dies after that, the command ends with exit 2 and does not start the daemon again. Linux then gives the path of the
running program as `.../qrun (deleted)`, and `definition` in `src/daemon.rs` takes it from `current_exe`:

`qrun: the daemon is not available: systemd does not start it: Failed to find executable .../qrun (deleted): No such file or directory, log ...`

Without a systemd user manager: `cannot start it: No such file or directory (os error 2)`. `docs/features/daemon.md`, "When the daemon goes away", promises that the command starts the daemon again
and goes on waiting. The queue stands still until the next command.

To see it on Linux, with a copy of `qrun` in a folder of your own and a `QRUN_HOME` of your own:

1. `./qrun run -- sleep 30 &`, then `./qrun run -- echo second &`.
2. `cp qrun fresh && mv fresh qrun`.
3. `kill -KILL` the process in `$QRUN_HOME/daemon/daemon.lock`.

Without step 2 the first prints `killed (exit 137)` and the second `ok`. macOS is not affected: it gives the path as it was.

**The release waits for this**: it is rare, and no job is lost, but it cannot be mended later for those who have 0.2.0, because the old program is the one that
fails. So it is done before.

## Acceptance criteria

- [x] After the steps above, with and without a systemd user manager, both commands go on as they do without step 2. The daemon is started from the file that is at the path now.
- [x] If there is no file at the path any more, the command ends with one line that names the path, exit 2, as today.
- [x] A test on Linux shows the first and fails without the change.
- [x] `docs/features/daemon.md`, "After an upgrade", says what a wait does that was started before the upgrade, also when the new version has a daemon that it cannot talk to (exit 2; the job stays in
      the queue).

## Notes

- `docs/research/2026-12-27-what-0-2-0-fixes-for-good.md`, part 2.

## Log

- 2026-12-27: filed by the research turn on the pueue boundary.
- 2026-12-27 (orchestrator): before the release, because an installed 0.2.0 can never be mended in this.
- 2026-12-28 (implementer): done.
  - **What changed.** The only place that asks for the path of the running program is `definition` in `src/daemon.rs` (`current_exe`; the other uses are in tests). It asked late, when the daemon was already gone.
    Now `main` finds the path out as its first step (`remember_program`), before anything can be replaced, and `definition` uses that. ` (deleted)` is never cut off, so a file whose name really ends so works too. `qrun detach-daemon` is
    started from that path and finds out its own in the same way. On macOS the value is the same as before.
  - **What stands at the path.** On Linux, just before a start, `launch` compares the file at the path with `/proc/self/exe`. If it is another file, or gone, `check_program` runs it with `--version`, for at most 5 seconds: only what answers
    `qrun ...` is started as the daemon. Nothing or a folder: `cannot start PATH: No such file or directory (os error 2)` or `Permission denied (os error 13)`, `; it was replaced or removed since this command began`. Another
    program: `PATH is not qrun any more; ...`. Always one line, exit 2, and the queued job stays.
  - **Not covered:** a file that is replaced in the moment between the start of the process and the first line of `main`, with a daemon that is gone too: exit 2, as before. If the program was only renamed or its folder moved, the
    command used to follow it; now it goes by the path, as on macOS and as criterion 2 says.
  - **For later versions:** an old wait calls `qrun detach-daemon` and `qrun --version` of the new program. Both are now in "Two versions at once" in `docs/architecture.md`.
  - **Tests on Linux:** `a_wait_from_before_an_upgrade_starts_the_new_program` (with a user manager, without, and with a program named `qrun- (deleted)`) and `a_wait_whose_program_is_gone_says_so` (nothing, a folder, another program, one
    that hangs). With `current_exe` asked late again, `cargo test --test integration -- a_wait_from_before a_wait_whose_program` fails in both: `cannot start .../bin/qrun (deleted)`.
  - **By hand on Linux** (Ubuntu 24.04, systemd 255), the steps of this ticket, with a user manager and with `XDG_RUNTIME_DIR` and `DBUS_SESSION_BUS_ADDRESS` unset, the new file being a build called 0.3.0: the first `killed (exit 137)`, the second `ok (exit 0)`. With
    a `pueue-lib` in it that calls itself 0.32.1: both `a daemon of another qrun version is running, which this one cannot talk to (pueue-lib 0.32.1, not 0.32.0): ...`, exit 2; `status` of the new one showed the second job as queued, and its `wait` got `ok (exit 0)`.
  - **By hand on macOS**, with nothing, a folder and a script at the path: exit 2 after about 10 seconds, `no answer in 10s: cannot connect to ...`, without the path, and the script was run. Left as it is, documented, and filed as `2026-12-28-macos-does-not-say-that-the-program-is-gone.md`.
  - **Checks.** `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check` pass on both systems. `scripts/q run -g heavy -- gtimeout 600 cargo test --no-fail-fast` on macOS: task 1236, exit 0, 257 integration and 130 unit tests. The same in the Linux machine with
    `timeout 600`: task 1235, exit 0, 262 and 129.
- 2026-12-28 (implementer), after the review:
  - `docs/features/daemon.md`, "After an upgrade", says that on Linux the path is that of the file and not of a link that led to it. Filed `2026-12-28-follow-the-link-that-led-to-the-program.md` (P3) for that case.
  - What does not answer with `qrun ...` in 5 seconds may still be a slow qrun, so the line is now `PATH does not answer as qrun; ...` in both cases (code, test, doc). The entry above has the old words.
  - Checks: `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check` pass on both systems, `cargo test --test docs` on the Mac: 5 passed. In the Linux machine, through the queue (task 1254, exit 0):
    `timeout 300 cargo test --test integration -- a_wait_whose_program_is_gone_says_so`, 1 passed. No full suites after this change; the merger runs them.
- 2026-12-28 (merger): merged and closed. Review verdict: approve with changes; the changes are in the commit "After review". What changed: on Linux, a `run` or `wait` that goes on through an upgrade
  starts the daemon again from the file at the path. Checks on the top of the stack, after a rebase onto `main`: `cargo build`, `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check` passed
  on macOS and Linux. `scripts/q run -g heavy -- gtimeout 600 cargo test` on macOS: task 1268, exit 0 (264 integration and 135 unit tests). On Linux, `timeout 600 cargo test` through the queue: task 1267,
  exit 0 (269 integration and 134 unit tests).
