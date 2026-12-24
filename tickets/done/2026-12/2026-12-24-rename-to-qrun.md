---
title: Rename the tool from agentq to qrun
status: done
milestone: 1. Agreed behaviour
priority: P1
area: cli
created: 2026-12-24
raised-by: agent
owner: unassigned
branch: 2026-12-24-rename-to-qrun
rejections: 0
---

## Problem

The human renamed the tool to `qrun` (`docs/decisions/2026-12-24-rename-to-qrun.md`):
the crate name `agentq` is taken on crates.io. The docs already say `qrun`; the code,
the tests and `README.md` still say agentq. Every other ticket of this milestone is
blocked by this one so that nothing is written twice.

## Acceptance criteria

- [x] `Cargo.toml`: package and binary are `qrun`; `license = "MIT"`; a `LICENSE` file
      with the MIT text (copyright line: the git author name and 2026).
- [x] Every message prefix is `qrun:`; the clap name is `qrun`.
- [x] Environment variables are `QRUN_GROUP`, `QRUN_CONFIG`, `QRUN_HOME`,
      `QRUN_PUEUE`. Directories are `~/.config/qrun` and `~/.cache/qrun`. The old
      names are not read.
- [x] The library crate is `qrun` (`use qrun::...`); tests use `CARGO_BIN_EXE_qrun`
      and private groups named `qrun-test-...`.
- [x] `README.md` says `qrun` throughout, including the "For agents" block, and has a
      short "Renamed from agentq" note: install `qrun`, move
      `~/.config/agentq/config.toml` to `~/.config/qrun/config.toml`, switch while
      the queue is empty (the two binaries do not see each other's saved results), and
      old logs stay in `~/.cache/agentq`.
- [x] The note at the top of `docs/goals.md` no longer says the code and README still
      say agentq.
- [x] `rg -i agentq` over `src/`, `tests/`, `Cargo.toml` and `README.md` finds only
      that note.
- [x] `.loop/config.toml` is not changed here; the ticket
      `2026-12-24-dogfood-queue-wrapper.md` changes its prefix.
- [x] Build, test (through the queue prefix), clippy and fmt pass.

## Notes

`docs/goals.md`, `docs/architecture.md`. Do not rename the GitHub repository or the
project folder. Do not add a pueue version check here; that is milestone 2.

## Log

- 2026-12-24: filed.
- 2026-12-24 (implementer): renamed package, library, messages, environment variables,
  directories, tests, README and the note in `docs/goals.md`; added `LICENSE` and
  `license = "MIT"`. `cargo build`, `cargo clippy --all-targets -- -D warnings` and
  `cargo fmt --check` exit 0. `rg -n -i agentq src tests Cargo.toml README.md` finds
  only the "Renamed from agentq" note (README lines 27-35). The test run is queued as
  `agentq run -g heavy -- cargo test -- --nocapture` (task 329), behind other
  projects' jobs; its result is logged below when it finishes.
- 2026-12-24 (implementer): `agentq run -g heavy -- cargo test -- --nocapture` (task
  329): exit 0, 12 unit and 5 integration tests passed, none skipped, ran 5.5s. The
  first wait on it ended with "pueue daemon is not running" because the daemon was
  restarted on purpose; the same command re-attached to the task.
- 2026-12-24 (merger): approved for merge. Crate, binary, messages, environment variables,
  directories, tests and README renamed to qrun; `LICENSE` added. After rebase onto `main`:
  `cargo build` exit 0; `agentq run -g heavy -- cargo test` exit 0 (12 unit, 5 integration
  passed); `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check` exit 0.
  Follow-up: `2026-12-24-config-errors-one-line.md`.
