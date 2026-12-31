---
title: Decide what the CI and the release do while GitHub has too few Macs
status: done
milestone: 3. Released
priority: P2
area: release
created: 2026-12-30
raised-by: agent
owner: loop-implementer
branch: 2026-12-30-write-down-how-the-loop-queues-and-lands
rejections: 0
---

## Problem

GitHub has too few Macs with Apple silicon. From 2026-12-24 to 2026-12-30, 74 of 117 of our jobs for one got it. GitHub expects public repositories to be back to normal over January and February
([numbers and sources](../../../docs/decisions/2026-12-30-a-job-without-a-machine-is-started-again.md)). Such a job is now started again by itself, up to eight tries. What could help more changes
which check runs where, or costs money, and that is yours to say (L17).

## Question

1. **The macOS job of the CI.**
   - a. It stays on Apple silicon and is repeated (recommended until the end of February). A push can then wait hours for its Mac result. The suite runs on Apple silicon before each merge anyway.
   - b. It moves to `macos-15-intel`, which got a machine 6 of 6 times. Lost: the only clean Mac with Apple silicon that runs the whole suite. The suite has never run on Intel, so it may first need work.
   - c. Both. A run without an Apple silicon machine stays red, but there is a result from a Mac.
2. **Pushes that change only docs and tickets** (30 of 104 by 2026-12-29) start every job, the Mac too.
   - a. They go on doing so (recommended: a push to `main` now ends the run before it, which saves much of this).
   - b. They start only the docs test. A push of code followed by one of docs then keeps its own run. Lost: a full run on commits that change no code.
3. **The release, if after eight tries there is still no Mac.**
   - a. Wait, and start it again later (recommended). Nothing is public by then, and the tag can stay.
   - b. Pay for a larger machine of GitHub for the one binary and its installer. GitHub says these have room. This needs the repository in an organization with a paid GitHub Team plan, and a payment card.
   - c. Build the Apple silicon binary on the Intel machine. It cannot be tried there, so an untested binary would be released. Not recommended.

## Answer

1a, 2a, 3a. (The human's "Yes" in chat on 2026-12-31 to the seven recommendations of the milestone 3 review pack.)

## Acceptance criteria

- [x] The workflows do what was answered, `docs/checks.md` lists each check that moved ("Moved or dropped"), and a decision record names the human.

## Log

- 2026-12-30: filed while working on `2026-12-30-a-red-ci-on-main-means-a-fault.md`.
- 2026-12-31: 1a, 2a and 3a, so no workflow changes and no check moved. Read again: `ci.yml` has `macos-latest` and no `paths`, `repeat.yml` repeats up to eight tries, and `docs/checks.md`, `docs/releasing.md` and "A red run" in the architecture say the same. `docs/checks.md` notes that it was
  asked. [Decision](../../../docs/decisions/2026-12-31-the-checks-stay-while-github-has-too-few-macs.md).
- 2026-12-31: checks on `7285894`, for all five tickets of this branch: `scripts/q run -g qrun-mac -- gtimeout 600 cargo test --no-fail-fast --test docs --test release --test ci --test integration`, task 1974, exit 0, 317 passed, 0 failed, waited 0.2 s, ran 1 min 36 s. Not run: the unit tests, the other test files, clippy, fmt, and Linux; no code changed.
- 2026-12-31: closed. 1a, 2a and 3a: no workflow changes and no check moved; decision record written. Review: approved with changes, all made. The merger's checks on `c6fcab0`: `cargo build`, `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check` passed; on macOS `cargo test --no-fail-fast` (task 1983) 540 passed, 0 failed, ran 1 min 58 s; on Linux, clippy passed (16 s) and `cargo test --no-fail-fast` (task 1982) 548 passed, 0 failed, the job ran 2 min 15 s.
