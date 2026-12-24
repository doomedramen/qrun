---
title: Never ignore a bad config file, and always name the reason
status: done
milestone: 1. Agreed behaviour
priority: P3
area: cli
created: 2026-12-24
raised-by: agent
owner: loop-implementer
branch: 2026-12-24-config-silently-ignored
rejections: 0
---

## Problem

`Config::load` in `src/config.rs` treats every read error as "no config file", so a file
that exists but cannot be read (no permission, not UTF-8) is silently ignored and every
group gets limit 1. `Config::parse` also ignores a `groups` value that is not a table
(`groups = 3`). `docs/features/groups.md` excuses only a missing file, and
`docs/features/run.md` (Errors) says a bad config is one line, exit 125. Found by
reading the code; the first case is also item 12 in
`docs/research/2026-12-24-spec-research.md`.

A related gap in the same file: `syntax_error` prints the TOML parser's message as the
reason. For a file that ends right after `gpu =` with no final newline that message is
empty, and the output is `qrun: bad config: line 2:` with no reason, although
`docs/features/groups.md` promises `line N: REASON`.

## Acceptance criteria

- [x] A config file that exists but cannot be read prints one line starting
      `qrun: bad config:`, exit 125, and queues nothing. Test.
- [x] A `groups` value that is not a table does the same. Test.
- [x] A missing config file is still not an error. Test.
- [x] When the parser's message is empty, the line carries a fallback reason. A unit test
      covers a file that ends right after `gpu =` with no final newline.
- [x] `docs/features/groups.md` states these cases.

## Log

- 2026-12-24: filed.
- 2026-12-24: took in `2026-12-24-config-error-empty-reason.md`, which changes the same
  few lines.
- 2026-12-24: done. `Config::load` treats only a missing file as no config; any other
  read error, and a `groups` that is not a table, is a bad config. A syntax error with
  no parser message says `not valid TOML`. Messages recorded in
  `docs/decisions/2026-12-24-config-read-error-lines.md`; `docs/features/groups.md`
  updated. The bad-config integration tests now point `QRUN_PUEUE` at a path that does
  not exist, so they also prove that the daemon is never contacted and nothing is queued.
  Evidence:
  - `cargo build`: exit 0. `cargo clippy --all-targets -- -D warnings` and
    `cargo fmt --check`: exit 0.
  - `agentq run -g heavy -- cargo test`: exit 0, 16 unit and 10 integration tests passed
    (daemon up, none skipped).
  - By hand, config file with mode 000, `qrun run -- true`: `qrun: bad config: cannot
    read PATH: Permission denied (os error 13)`, exit 125. The automated tests use a
    non-UTF-8 file and a directory instead, because mode 000 does not stop root.
- 2026-12-24: closed. Review verdict: approve, no follow-ups. Rebased on main; `cargo build`, `cargo clippy --all-targets -- -D warnings && cargo fmt --check` and `agentq run -g heavy -- cargo test` (16 unit, 10 integration) all exit 0.
