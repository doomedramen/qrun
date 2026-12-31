---
title: Find out whether cargo install warns about rust-objcopy on every Mac
status: open
milestone: 4. After the release
priority: P3
area: release
created: 2026-12-31
raised-by: agent
owner: unassigned
branch:
rejections: 0
---

## Problem

On this Mac, `cargo install` of the packaged crate ends well, but prints a warning of eight lines: ``stripping debug info with `rust-objcopy` failed: signal: 6 (SIGABRT)``, because that
program of the Rust toolchain does not find `libLLVM.dylib` (`Library not loaded: @rpath/libLLVM.dylib`). The file lies in `lib/` of the toolchain, and is looked for in `lib/rustlib/aarch64-apple-darwin/lib/`.
The `qrun` that is built works. A stranger may take the warning for a failure.

## Acceptance criteria

- [x] It is known whether a fresh toolchain on a Mac does this too: the log of `cargo install on macos-26` in a run of `Try a release` shows it.
- [ ] If it does, [installing](../../docs/installing.md) says in a line that it is harmless, or `Cargo.toml` avoids it if that costs nothing. If not, this is closed with the reason.

## Notes

- Seen with cargo 1.99.1, with `--locked` and without. In the CI and the release workflow nobody has looked for it.

## Log

- 2026-12-31: filed while rehearsing the release.
- 2026-12-31 (implementer of the rehearsal): it does not. The log of `cargo install on macos-26` in run 52887907222 builds the crate with `--locked` and has no `rust-objcopy` and no warning about stripping. What is left is to close this
  with that reason.
- 2026-12-31 (orchestrator): moved behind 0.2.0, as the human decided on 2026-12-30 for small tickets that a new user hardly meets.
