---
title: Choose how somebody can report a security hole in private
status: done
milestone: 3. Released
priority: P3
area: release
created: 2026-12-29
raised-by: agent
owner: loop-implementer
branch: 2026-12-30-write-down-how-the-loop-queues-and-lands
rejections: 0
---

## Problem

The README sends every report to public issues. There is no `SECURITY.md`, and GitHub shows no security policy. qrun by design runs commands outside the sandboxes of agents, so whoever reviews it looks for that first, and whoever finds a hole can only publish it.
The release does not wait for this.

## Question

Which way do you want? Only you can turn on the first, and the second publishes an address of yours.

1. **GitHub's private reporting (recommended).** You turn it on: repository Settings, "Advanced Security", "Private vulnerability reporting". An agent then writes a `SECURITY.md` of a few lines that points to it, and says what counts as a hole: that `qrun run` runs any command with
   the user's rights is on purpose.
2. A `SECURITY.md` with an e-mail address that you name.
3. Nothing for now: reports stay public.

## Answer

Option 1: GitHub's private reporting. The human switches it on; an agent writes `SECURITY.md`. (The human's "Yes" in chat on 2026-12-31 to the seven recommendations of the milestone 3 review pack.)

## Log

- 2026-12-29: filed from the bug hunt before the first release (`docs/research/2026-12-29-bug-hunt-before-the-first-release.md`).
- 2026-12-31: option 1 done as far as an agent can: `SECURITY.md`, linked from the README, and a [decision](../../../docs/decisions/2026-12-31-security-holes-are-reported-through-github.md). It says what to do if "Report a vulnerability" is not shown, so it is true before the human switches
  the reporting on. **Still to do by the human**: repository Settings, "Advanced Security", "Private vulnerability reporting".
- 2026-12-31: checks on `7285894`, for all five tickets of this branch: `scripts/q run -g qrun-mac -- gtimeout 600 cargo test --no-fail-fast --test docs --test release --test ci --test integration`, task 1974, exit 0, 317 passed, 0 failed, waited 0.2 s, ran 1 min 36 s. Not run: the unit tests, the other test files, clippy, fmt, and Linux; no code changed.
- 2026-12-31: closed. `SECURITY.md`, linked from the README. Switching on GitHub's private reporting is still the human's step. Review: approved with changes, all made. The merger's checks on `c6fcab0`: `cargo build`, `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check` passed; on macOS `cargo test --no-fail-fast` (task 1983) 540 passed, 0 failed, ran 1 min 58 s; on Linux, clippy passed (16 s) and `cargo test --no-fail-fast` (task 1982) 548 passed, 0 failed, the job ran 2 min 15 s.
