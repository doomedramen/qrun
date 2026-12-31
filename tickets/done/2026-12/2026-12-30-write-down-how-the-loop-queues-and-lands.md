---
title: Decide in which queue group the loop runs its suites, and when a full suite may be left out
status: done
milestone: 3. Released
priority: P2
area: tests
created: 2026-12-30
raised-by: agent
owner: loop-implementer
branch: 2026-12-30-write-down-how-the-loop-queues-and-lands
rejections: 0
---

## Problem

The full suite is asked for more often than it tells something new, and by the written rules it waits in a group that all projects on this machine share. Measured over six days
([finding](../../../docs/research/2026-12-30-tune-up.md)):

- In the group `heavy` a full suite on the Mac waited 39 minutes on average since 2026-12-27, in `qrun-mac` 1 minute. All suites together waited 99 hours for 7.8 hours of running.
- The loop has used `qrun-mac` and `qrun-linux` since 2026-12-29, but `.loop/config.toml`, `.loop/local.md` and "Dogfooding" in `docs/architecture.md` still say `heavy`. Who follows them waits again.
- The price of the own groups: the suite runs beside the heavy jobs of other projects. It took 206 s in place of 87 s, and 16 of 37 failed in place of 13 of 64. That day was also the busiest one, so not all of it is due to the groups.
- 24 full suites ran for research branches until 2026-12-27. All passed.
- About 51 full suites on the Mac (an estimate) ran on code that had passed already. Three failed, each by an unreliable test. One of the three led to a real fault of qrun.
- On 2026-12-29 stacks of up to seven branches landed with one suite on each system. The merger's brief says one branch at a time.

## Question

May these entries go into `.loop/local.md`? Each can be answered by itself.

1. **Groups of the loop's own.** Full suites run in `qrun-mac` and `qrun-linux`, each with a limit of 1, and no longer in `heavy`.
   This changes what you decided on 2026-12-24, that heavy jobs of different projects never overlap ([decision](../../../docs/decisions/2026-12-24-dogfood-the-queue.md)): a benchmark of another project would then run beside our suite.
   - a. Yes (recommended, if no other project measures times in `heavy`).
   - b. No: back to `heavy`, with the long waits and fewer failures.
2. **Several finished branches land with one suite** (recommended: yes). The merger stacks approved branches and runs the checks once on top, on each system. If a check fails, it lands the branches one by one.
3. **A branch that changes only files in `docs/`, `tickets/`, `milestones/` and `.loop/`, or `STATUS.md` and `ROADMAP.md`, needs `cargo test --test docs` only** (recommended: yes). The one other test that reads a doc is in `tests/integration.rs`
   (`docs/using.md`, the constant `DETACH`), so a branch that changes that file runs the integration tests too.
4. **The reviewer does not repeat a full suite that passed on the same commit** (recommended: yes). The reviewer looks the result up by the task number in the log, and runs the ticket's own tests, also without the change. The merger's suite stays.
   What is lost: a second chance to meet an unreliable test.
5. **After a push the merger looks at the last finished CI run of `main`** (`gh run list --branch main`) (recommended: yes). A failed test gets a ticket. If GitHub had no machine, `gh run rerun ID --failed`. Today no brief tells anyone to look.

## Answer

Yes to all five points, 1a included. (The human's "Yes" in chat on 2026-12-31 to the seven recommendations of the milestone 3 review pack.)

## Acceptance criteria

- [x] What was answered with yes stands in `.loop/local.md`. The prefix in `.loop/config.toml`, "Dogfooding" in the architecture and `docs/checks.md` agree with it, and a decision record names the human.

## Log

- 2026-12-30: filed by the tune-up.
- 2026-12-31: all five points are in `.loop/local.md`. The prefix in `.loop/config.toml` is `scripts/q run -g qrun-mac --`; "Dogfooding" and `docs/checks.md` agree. [Decision](../../../docs/decisions/2026-12-31-the-loop-has-queue-groups-of-its-own-and-lands-in-stacks.md), which also changes a part of
  that of 2026-12-24 on dogfooding. Details that the answer left open: a suite still counts as "on the same commit" if only files of point 3 changed after it (else the log entry itself would undo it), and `README.md` and `SECURITY.md` are not files of point 3, so this branch
  itself needs the full checks before the merge.
- The second criterion, to measure again at the next tune-up, is a ticket of its own now, so that this one can close: `tickets/draft/2026-12-31-measure-the-loops-own-groups-again.md`.
- 2026-12-31: checks on `7285894`, for all five tickets of this branch: `scripts/q run -g qrun-mac -- gtimeout 600 cargo test --no-fail-fast --test docs --test release --test ci --test integration`, task 1974, exit 0, 317 passed, 0 failed, waited 0.2 s, ran 1 min 36 s. Not run: the unit tests, the other test files, clippy, fmt, and Linux; no code changed.
- 2026-12-31: approved with changes; all six made. Checks on `2d297a1`, after the rebase: `scripts/q run -g qrun-mac -- gtimeout 600 cargo test --no-fail-fast --test docs --test unload --test integration`, task 1980, exit 0, 314 passed, 0 failed, waited 0.3 s, ran 1 min 44 s.
- 2026-12-31: closed. the loop has queue groups of its own and lands in stacks (`.loop/local.md`, the prefix in `.loop/config.toml`, the architecture, `docs/checks.md`). Measuring again is a draft ticket of its own. Review: approved with changes, all made. The merger's checks on `c6fcab0`: `cargo build`, `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check` passed; on macOS `cargo test --no-fail-fast` (task 1983) 540 passed, 0 failed, ran 1 min 58 s; on Linux, clippy passed (16 s) and `cargo test --no-fail-fast` (task 1982) 548 passed, 0 failed, the job ran 2 min 15 s.
