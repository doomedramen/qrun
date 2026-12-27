---
title: Show Gemini CLI a sign of life while waiting, and the "do not poll" line
status: done
milestone: 3. Released
priority: P2
area: cli
created: 2026-12-24
raised-by: human
owner: loop-implementer
branch: 2026-12-24-gemini-cli-wait-and-status
rejections: 0
---

## Problem

Gemini CLI cancels a command that prints nothing for 5 minutes, and `run` and `wait` are silent until the
job ends. It also runs commands in a pseudo-terminal, so qrun takes it for a person, and a repeated
`status` always prints the full table. The human chose to treat it specially in both cases
(`docs/decisions/2026-12-24-gemini-cli-exceptions.md`).

## Acceptance criteria

The behaviour is decided: "Under Gemini CLI" in `docs/features/run.md` and in `docs/features/status.md`.

- [x] With `GEMINI_CLI=1`, `run` and `wait` print the line on stderr after every 4 minutes of waiting, in
      its form for a queued and for a running job. What they print on stdout, and the exit code, do not
      change.
- [x] With `GEMINI_CLI=1`, a repeated `status` at a terminal gives the "do not poll" line.
- [x] Without the variable, or with another value, nothing changes in either case.
- [x] Each behaviour has a test that fails on the commit before the change. No test waits for minutes: when
      a line is due is decided in a function that takes the time, and that is unit-tested.
- [x] Tried in Gemini CLI itself with a wait of more than 5 minutes, if it is installed and signed in on
      this Mac. If not, the log says that it was not tried. Do not install it or sign in.
- [x] Both docs lose their "To be built in milestone 3" and name the tests under "Works when". The README
      mentions both in one sentence.

## Notes

- `docs/research/2026-12-24-waiting-in-each-harness.md`, parts 3 and 4. Read again whether the 5 minutes and
  the variable still hold: these tools change every few weeks.
- `wait_for` and `status` in `src/cmd.rs`, `repeats` in `src/status_last.rs`. `, N ahead` comes from
  `2026-12-24-notes-of-run-and-submit.md`.
- Colour at a terminal stays as it is; the human was not asked about it.

## Log

- 2026-12-24: filed from the human's answer of the same day.
- 2026-12-26: checked while preparing milestone 3: the functions are where the notes say, and `2026-12-24-notes-of-run-and-submit.md` is done.
- 2026-12-26 (implementer): built.
  - `SignOfLife` in `src/cmd.rs` holds when a line is due. `run` and `wait` take the longest silence as an argument, which
    `main` gets from `cmd::silence()`: 4 minutes where `GEMINI_CLI` is `1`, otherwise none, and then the loop asks no clock.
    `cancel` uses the same loop and never prints the line. `config::gemini_cli()` is the one place that reads the variable.
  - `out::stderr_unless_blocked` asks `poll` first, so that a full pipe cannot hold up the wait; the line is then tried again at
    the next look. Errors of the write are ignored. Added to `docs/features/run.md`, "Under Gemini CLI".
  - The tests of the wait run the test program again as a `run` or a `wait` with a silence of 0, so qrun has no setting for tests.
  - Checked again in Gemini CLI's docs and source, branch `main`, 2026-12-26: `tools.shell.inactivityTimeout` is 300 seconds, any
    output starts it again, `GEMINI_CLI` is `1` for each command, and `enableInteractiveShell` is `true`.
  - Not tried in Gemini CLI itself: there is no `gemini` on the `PATH`.
  - Tried instead with queues of its own. `GEMINI_CLI=1 qrun wait 1` in a pseudo-terminal, 8m50s: `still queued, 1 ahead` after
    4m00s, `still running, 3m40s` after 8m00s, exit 3. The same into pipes: both lines on stderr, stdout only the report. The
    same without the variable: only the report. CPU time of the three: 2.11, 2.12 and 2.09 s.
    A `run` whose daemon was stopped after 60 s: `still running, 2m59s` after 4m00s, exit 4.
  - Before the change (`target/release/qrun` of `main`), a second `status` in a pseudo-terminal with `GEMINI_CLI=1` printed
    `queue empty` again; now it prints the one line. The tests of the wait do not compile on the commit before.
  - `scripts/q run -g heavy -- cargo test`: first 12 failures (task 832), all in tests that copy the variables of the test helper,
    which had come to hold a removed one. Helper changed; then all passed (task 835): 118 unit, 229 integration, 3 + 4 others.
    `cargo build`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check`: no findings. Not run on Linux.
- 2026-12-27 (implementer): from the review: the child of the tests, `waits_as_a_child`, may start no process any more
  (`RLIMIT_NPROC` 0), so that qrun cannot start the test program as the daemon there. Tried with a temporary test that stops the
  daemon first (task 846): the child ended with `the daemon is not available`, and no daemon was started. Root is exempt.
  The five touched tests pass (task 853); task 850 failed only because it ran a stale build with the temporary code.
- 2026-12-27 (merger): closed. `run`, `wait` and `status` treat Gemini CLI as decided; review verdict: approved with changes, the
  change made on the branch. On the branch rebased onto `main`: `cargo build`, `cargo clippy --all-targets -- -D warnings`,
  `cargo fmt --check`: exit 0; `scripts/q run -g heavy -- cargo test`: exit 0 (task 855). On Linux (task 856, `qrun-linux`):
  clippy, the four tests of the wait with the helper, then `cargo test`: all passed.
