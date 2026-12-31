---
title: Decide what qrun promises to keep the same in later versions
status: done
milestone: 3. Released
priority: P2
area: docs
created: 2026-12-29
raised-by: agent
owner: loop-implementer
branch: 2026-12-30-write-down-how-the-loop-queues-and-lands
rejections: 0
---

## Problem

From 0.2.0 on, strangers build on qrun: scripts read its exit codes and `status --json`, and projects have the block for agents in their
`AGENTS.md`. Nothing tells them what they can rely on, and nothing tells an agent that works on qrun what it may no longer change. The version number says only that
it is not 1.0.

## Question

What do we promise in public?

1. **A short section in `docs/using.md`** (recommended), linked from the README:
   - These stay as they are, and if one has to change, the second number of the version goes up (0.2 to 0.3) and the notes of that release say so first: the
     commands and their options, the exit codes, the names and meaning of the fields in `status --json` and in the saved `.json`, the three
     `QRUN_` variables, the config file, and where the files are. New options, fields and states can come at any time.
   - Whatever an older block for agents tells an agent to do goes on working.
   - The text for people and agents can change in every version: scripts take the exit code and the JSON. The one exception is `submit`, which prints
     only the ID on stdout.
   - A newer Rust can be needed to build any new version.
2. **The same, but only for us**, in `docs/architecture.md`. Agents keep to it, and nobody outside is promised anything.
3. **Nothing.** Whoever builds on qrun finds out.

The price of 1: a later change to one of these needs a new second number and a line in the notes. It is no promise that nothing changes: that is why the
first release is not called 1.0. The release does not have to wait for it.

## Answer

Option 1: a short section in `docs/using.md`, linked from the README. (The human's "Yes" in chat on 2026-12-31 to the seven recommendations of the milestone 3 review pack.)

## Notes

- just, uv, ripgrep and cargo-nextest each say this in their own way: `docs/research/2026-12-29-what-binds-us-after-the-release.md`, part 1.
- With 1 or 2, a test keeps the calls in the block of 0.2.0 working.

## Log

- 2026-12-29: filed by the research turn on CLI release practice.
- 2026-12-31: option 1 done. "What stays the same" in `docs/using.md`, linked from the README; a line in `docs/releasing.md`; [decision](../../../docs/decisions/2026-12-31-what-stays-the-same-is-promised-in-public.md). Checked before it was written: commands and
  options against `src/main.rs`, the fields and their meaning against `src/cmd.rs` and a trial with a `QRUN_HOME` of its own (`status --json` and a saved `.json`), codes, variables, config and places against `src/` and the architecture. `src/` is the same as in the commit to be
  released (`git diff --stat d373441 main -- src` is empty), so all of it is true of 0.2.0. The promise about blocks begins with that of 0.2.0. Its test is `tickets/open/2026-12-31-a-test-keeps-the-calls-of-the-0-2-0-block-working.md`.
- 2026-12-31: checks on `7285894`, for all five tickets of this branch: `scripts/q run -g qrun-mac -- gtimeout 600 cargo test --no-fail-fast --test docs --test release --test ci --test integration`, task 1974, exit 0, 317 passed, 0 failed, waited 0.2 s, ran 1 min 36 s. Not run: the unit tests, the other test files, clippy, fmt, and Linux; no code changed.
- 2026-12-31: closed. "What stays the same" is in `docs/using.md`, linked from the README. Its test is a ticket in `open/`. Review: approved with changes, all made. The merger's checks on `c6fcab0`: `cargo build`, `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check` passed; on macOS `cargo test --no-fail-fast` (task 1983) 540 passed, 0 failed, ran 1 min 58 s; on Linux, clippy passed (16 s) and `cargo test --no-fail-fast` (task 1982) 548 passed, 0 failed, the job ran 2 min 15 s.
