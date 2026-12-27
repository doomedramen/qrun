---
title: Put only what the build needs into the published crate, as version 0.2.0
status: in-progress
milestone: 3. Released
priority: P1
area: release
created: 2026-12-24
raised-by: agent
owner: loop-implementer
branch: 2026-12-24-crate-holds-only-the-crate
rejections: 0
blocked-by: 2026-12-24-instructions-true-in-each-harness.md
---

## Problem

`cargo publish` would upload 290 files (on 2026-12-26; the number grows with the tickets): also `tickets/`,
`docs/`, `milestones/`, `.loop/` and `.claude/`. A published version can never be deleted or replaced. `Cargo.toml` also names no
`repository`, which the page on crates.io links to. The milestone asks for `cargo install qrun` from
crates.io.

## Acceptance criteria

- [ ] `Cargo.toml` has an `include` list. `cargo package --list` shows the sources, `README.md`,
      `LICENSE` and cargo's own files, and nothing else.
- [ ] `Cargo.toml` has `repository`, and `cargo package` prints no warning about metadata.
- [ ] `cargo package` with its check build passes, and the binary built from the package runs a job.
- [ ] CI fails when a file outside the list gets into the package.
- [ ] The version is 0.2.0, in `Cargo.toml` and `Cargo.lock`, and `qrun --version` prints it. The docs that say what qrun is now
      say so too (`docs/knowledge.md`, "What exists today (v0.1.0)").
- [ ] `description` can be understood without knowing pueue, and there are `keywords` and `categories` that crates.io accepts.
- [ ] The first doc comment of `src/lib.rs` says that the library is no public interface and changes without notice.

## Notes

- `docs/decisions/2026-12-26-how-the-first-release-is-made.md`, 1 and 7.
- Finding: `docs/research/2026-12-24-release-path.md`, part 2. The list tried there:
  `include = ["/src/**", "/README.md", "/LICENSE"]`, 18 files.
- An agent does not publish. The first version is published by the human, from their own account.

## Log

- 2026-12-24: filed by the research turn on CLI release practice.
- 2026-12-25: number of files brought up to date.
- 2026-12-26: blocked by `2026-12-24-instructions-true-in-each-harness.md`. The human wants that one first in milestone 3, and both
  change the README.
- 2026-12-26: checked while preparing milestone 3: number of files brought up to date; version, description and the library added; the links of
  the README moved to `2026-12-26-readme-for-a-newcomer.md`, which writes them.
