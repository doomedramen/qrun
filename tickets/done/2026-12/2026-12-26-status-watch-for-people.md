---
title: Add `qrun status --watch`, a live table for a person at a terminal
status: done
milestone: 3. Released
priority: P2
area: cli
created: 2026-12-26
raised-by: human
owner: loop-implementer
branch: 2026-12-26-status-watch-for-people
rejections: 0
blocked-by: 2026-12-24-gemini-cli-wait-and-status.md
---

## Problem

A person who wants to see the queue move runs `while true; do clear; date; qrun status; sleep 5; done`. It flickers, shows a
change late, and counts as a check each time: an agent that asks for the status meanwhile gets the "no change" line and never the table
(`docs/features/status.md`, "A repeated check").

The human asked for a live view on 2026-12-26 and agreed to this form: a flag of `status` and not a command `watch`, because an agent could take
`watch` for `wait`; for people only, because polling by agents is what qrun is there to end; and nothing more than the table.

## Acceptance criteria

- [x] `docs/features/status.md` describes the flag, `docs/knowledge.md` has it under "In scope", and a decision record marked as made by the
      human gives the reasons above.
- [x] At a terminal `qrun status --watch` shows the time and the table that `status` prints, and draws it again in place, without
      flicker, about once a second. It fits a window that is too small or changes its size.
- [x] Ctrl-C ends it at once, with the last table and the cursor left on the screen as they should be, also after an error.
- [x] If stdout is not a terminal, or `GEMINI_CLI` is `1`, it prints one line on stderr that points to `qrun wait ID`, and ends with
      the exit code of a usage error. The same with `--json`.
- [x] It does not count as a previous call for "A repeated check": an agent that asks while somebody watches gets what it would get
      without that.
- [x] It neither starts a daemon nor keeps an idle one alive. With no daemon it shows an empty queue; when one starts or is replaced it goes on.
- [x] Watching costs next to nothing: the CPU time of a minute, for qrun and the daemon, is in the log. A benchmark may be running.
- [x] `--help` says that it is for a person. The README's block for agents does not name it.
- [x] No keys, no scrolling, no cancelling from the view.
- [x] A test for each statement, with a pseudo-terminal where one is needed, named under "Works when".

## Notes

- `src/status_last.rs`; `docs/decisions/2026-12-24-status-repeat-check.md`; `docs/decisions/2026-12-24-gemini-cli-exceptions.md`;
  `docs/decisions/2026-12-24-daemon-ends-itself-when-idle.md`.
- `status` today may start the daemon. Whether the flag can ask without that is for the implementer to find out.

## Log

- 2026-12-26 (orchestrator): filed at the human's request.
- 2026-12-27 (implementer): built in `src/watch.rs`; `cmd::table` and `Client::look` are split off from `status` and `probe`. How it draws, why
  `TERM=dumb` is refused too and the words without a daemon: `docs/decisions/2026-12-27-how-a-watch-draws-and-what-it-says.md`. No new dependency.
  `src/stopped.rs` stays apart: the watch changes nothing about the terminal, so it needs no handler for its end, only one for CONT that sets a flag.
  - CPU of a minute, release build, Mac, 7 jobs, `qrun status --watch` in a pseudo-terminal (`wait4` for qrun, `ps -o time=,utime=` for the
    daemon): qrun 0.030 s user + 0.027 s system, 46 kB written; the daemon 0.05 s, against 0.03 s in a minute that nobody watched. No process is started.
  - By hand in bash in `screen` on the Mac: start, Ctrl-Z, `echo between`, `fg`, Ctrl-C. All that bash had written was still there, the exit code
    was 130, and `stty -a` showed icanon, isig and echo on.
  - The first run of the new tests (`cargo test watch`, task 909, without a limit) hung for 7 h 23 min and held the group `heavy`; the coordinator
    cancelled it. Cause, shown with small programs in a pseudo-terminal: on macOS a session leader that exits waits until what it has
    written to its terminal was read, for as long as somebody else holds the terminal too, also after KILL. Reading frees it at once. The test waited for
    the end without reading. It is a fault of the test, not of qrun: `sh` and `sleep` hang in the same way. The tests now read while they wait, close the terminal
    before they end a watch, and each wait has a limit. The real watch, as the child of a shell and as the first program of a terminal that nobody
    read, also after Ctrl-S, ended within 0.7 s of Ctrl-C, TERM and KILL.
  - Two tests had failed in that run: one compared a line cut to a window that was too narrow with a whole one, the other asked for the settings on the side of the
    terminal that macOS closes when its first program ends. Both were faults of the tests.
  - The daemon left by that run (82141) had no unfinished job and did not end when idle, because the test had renamed its socket: a daemon asks
    itself over its socket whether it is idle, and stays if it gets no answer (`idle` in `src/daemon.rs`). It was ended with TERM, and its folder removed.
  - Raised: `2026-12-27-status-prints-codes-of-a-command-raw.md`.
  - Checks: `cargo build` ok, `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check` clean on the Mac, clippy also on Linux (OrbStack).
    Mac, `scripts/q run -g heavy -- gtimeout 600 cargo test`: task 915 had 248 passed and 1 failed,
    `a_job_that_the_system_ends_while_it_is_cancelled_is_cancelled`, a test of `cancel` that signals a job that may be gone
    (`2026-12-27-hangup-test-signals-a-job-that-is-gone.md`). It was run once more for that reason: task 919, exit 0, 249 passed there.
    Linux, the same with `timeout 600`: task 916, exit 0, 250 passed there.
- 2026-12-27 (merger): merged, `qrun status --watch` is added. Review: approved without changes. Checks on the branch rebased on `main`: `cargo build`,
  `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check` and `cargo test --no-run` exit 0; `scripts/q run -g heavy -- gtimeout 600 cargo test`
  (task 926) exit 0, 249 + 3 + 4 passed; Linux (OrbStack) clippy and `timeout 600 cargo test` (task 927) exit 0, 250 + 3 + 4 passed.
