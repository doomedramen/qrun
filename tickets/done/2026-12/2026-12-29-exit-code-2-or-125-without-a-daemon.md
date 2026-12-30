---
title: End with 125, not 2, when the queue cannot be reached
status: done
milestone: 3. Released
priority: P2
area: cli
created: 2026-12-29
raised-by: agent
owner: loop-implementer
branch: 2026-12-29-exit-code-2-or-125-without-a-daemon
rejections: 0
---

## Problem

`qrun run` ends with the exit code of the job. If the queue itself cannot be reached, it ends with 2, and with 125 for every other fault of
qrun. But 2 is also what `make` returns whenever a target fails, so for `qrun run -- make test` a script cannot tell "the tests failed" from
"the tests never ran" by the code. Only the text shows it: without a result line, the job's code is not known. Programs of the same kind keep to codes that
jobs hardly use: `docker run` has 125 for a fault of its daemon, `timeout` has 125 for a fault of its own, and qex has 125 too.

The 2 has been there since the first version, and no decision gives a reason for it. After the release, scripts of other people may rely on it, so
this is the time to change it. The release does not have to wait: without an answer it stays 2.

## Question

Which code should it be when the queue cannot be reached?

1. **125, as for every other fault of qrun** (recommended). Then one code means "this is not the job's result". The price: about thirty places in the
   docs, one word in the block for agents, and the tests. A script can no longer tell by the code that it was the daemon; the line on stderr says so.
2. **Leave it at 2.** Costs nothing. The docs already say that a job can end with 2 as well and that the result line tells the two apart.

## Answer

2026-12-29, by the human: option 1, 125.

## Acceptance criteria

- [x] Every command that ended with 2 of its own ends with 125, with the same line on stderr as before. No code of qrun's own is 2 any more. A job that ends with 2 still gives 2.
- [x] A test shows both: `run` without a queue that can be reached ends with 125, and a job's own 2 is passed on.
- [x] `docs/architecture.md`, `docs/using.md`, the feature docs, the README and `src/instructions.md` say 125, and none still names 2 as a code of qrun. Records of the past (`docs/decisions/`, `docs/research/`, closed tickets) keep their text.
- [x] A decision record, made by the human, with the option not taken.
- [x] What an agent does with an older block ("After 2 or 125 read the message") stays right.
- [x] Open tickets whose criteria ask for exit 2 say 125.

## Notes

- `docs/architecture.md`, "Exit codes"; `docs/using.md`, "Exit codes"; `docs/features/daemon.md`, "Errors"; `src/instructions.md` ("After 2 or 125").
- `docs/research/2026-12-29-what-binds-us-after-the-release.md`, part 2.

## Log

- 2026-12-29: filed by the research turn on CLI release practice.
- 2026-12-29: answered by the human, moved to `open/`. Best done when no other branch that adds an exit 2 is in flight.
- 2026-12-30: built. Every error of qrun ends with 125 (`src/main.rs`). Inside the program the two kinds stay apart, because `run`, `wait` and `cancel` go on
  differently when the daemon is gone: `Error::DAEMON` is now a kind (`Code::Daemon`) and no number. `e.code == Error::DAEMON` reads as before.
  - The hidden `qrun daemon` ended with 2 in one case, a folder of another user, and now ends with 125 too. Nothing goes by its code: launchd and systemd get no rule
    that depends on it, and the line `it ended at once (exit status: ...)` only prints it. So that line can say 125 where it said 2.
  - The 2 of a job, of `getent`, of a shell and of the usage errors of `scripts/release` and `scripts/licences` stay.
  - An older block, "After 2 or 125 read the message": 125 is in it, and a 2 without a result line can only come from an older qrun. Right for both.
  - Open tickets: two criteria now say 125. What others say was seen with exit 2 stays as it was seen. No text of the two other tickets in progress was touched.
  - Decision: `docs/decisions/2026-12-29-exit-125-when-the-queue-cannot-be-reached.md`.
- 2026-12-30: evidence, on macOS. Not run on Linux; the merger does.
  - New test `only_a_job_ends_with_2`: fails with the old codes put back in `src/main.rs` (`left: Some(2)`, `right: Some(125)`), passes with the change (2 s).
  - `cargo build`: ok (1m58s, from nothing). `cargo clippy --all-targets -- -D warnings && cargo fmt --check`: ok (47 s).
  - `scripts/q run -g qrun-mac -- gtimeout 600 cargo test`: ok, exit 0, waited 0 s, ran 2m03s; 290 integration tests and 180 unit tests, none failed.
- 2026-12-30: closed by the merger. Every error of qrun ends with 125, and 2 is only ever a job's own. Review: approved. Checks on the merged head are in the merger's entry below.
- 2026-12-30: the shell script in `linux::a_command_in_a_pid_namespace_of_its_own_does_not_take_a_job_for_gone` still asked for 2, twice; now 125, and no other test does. On Linux the tests of this branch pass: `cargo test --test integration -- NAMES` 23 of 23 (21 s), `cargo test --lib` for the two unit tests (under 1 s); clippy and fmt pass on macOS. The 12 failures of the merger's run on macOS (`no answer in 10s`) are not from this change: `src/daemon.rs` and `src/launch.rs`, which start the daemon, are as on `main`, and the kinds of errors are told apart exactly where the numbers were. The user's login session had been ended by accident: the queue's daemon was started again at 11:35:07 UTC, the run began at 11:35:08, and the first integration tests began about 11:35:43, while macOS was still starting the new session. The full suite on macOS has to be run again before the merge.
- 2026-12-30: merger, checks on the merged head. macOS: build (3 s), clippy (13 s) and fmt (under 1 s) pass; `scripts/q run -g qrun-mac -- gtimeout 600 cargo test --no-fail-fast` 491 passed, 0 failed, ran 1m57s after 0.2 s of waiting. None of the 12 earlier failures came back. Linux (`qrun-linux`): clippy (13 s), and `cargo test --no-fail-fast` 496 passed, 0 failed (107 s; job ran 2m01s after 0.2 s of waiting).
