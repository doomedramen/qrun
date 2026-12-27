---
title: Put only what the build needs into the published crate, as version 0.2.0
status: done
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

- [x] `Cargo.toml` has an `include` list. `cargo package --list` shows the sources, `README.md`,
      `LICENSE` and cargo's own files, and nothing else.
- [x] `Cargo.toml` has `repository`, and `cargo package` prints no warning about metadata.
- [x] `cargo package` with its check build passes, and the binary built from the package runs a job.
- [x] CI fails when a file outside the list gets into the package.
- [x] The version is 0.2.0, in `Cargo.toml` and `Cargo.lock`, and `qrun --version` prints it. The docs that say what qrun is now
      say so too (`docs/knowledge.md`, "What exists today (v0.1.0)").
- [x] `description` can be understood without knowing pueue, and there are `keywords` and `categories` that crates.io accepts.
- [x] The first doc comment of `src/lib.rs` says that the library is no public interface and changes without notice.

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
- 2026-12-27: done by the implementer. `Cargo.toml`: version 0.2.0, `include`, `repository`, `description`, `keywords`, `categories` (both slugs are in the
  list of crates.io). The list is narrower than `/src/**`, because `include` also takes files that git does not know: only `.rs` files and
  `src/instructions.md`. CI has a new job, `The published crate`. Docs: architecture ("The published crate", "CI", "Stack") and knowledge.
  Evidence, on macOS:
  - `cargo package --locked --list`: 26 files, 19 `.rs` files, `src/instructions.md`, `README.md`, `LICENSE`, `Cargo.toml`, `Cargo.toml.orig`, `Cargo.lock`
    and `.cargo_vcs_info.json`.
  - `cargo package --locked`: exit 0, 129.5 KiB compressed, check build included. No warning about metadata; four say that a test in `tests/` is ignored, as
    it is not in the package. `cargo publish --dry-run --locked`: exit 0, without a token.
  - The two commands of the CI's list check, run with `bash -e`: exit 0 as it is, exit 1 and the name of the file with `/docs/goals.md` added to `include`.
    The job itself has not run on GitHub, as nothing was pushed.
  - The `.crate` unpacked outside the repository, `cargo install --path ... --locked --root ...` there through the queue: exit 0; `qrun --version` prints
    `qrun 0.2.0`, and it ran the jobs of the next point.
  - Upgrade, with a `QRUN_HOME` of its own: a copy of the installed 0.1.0 had one job running and two queued when its program was replaced by the 0.2.0
    from the package, by rename as `cargo install` does. `status`, `log`, `submit`, `cancel`, attaching and `wait` of 0.2.0 worked with the old
    daemon, which stayed the same process. Both jobs from before ended with exit 0, the new one with its own exit 3, the cancelled one 130. Then
    the old daemon was stopped with one job running and one queued: `killed (exit 137)`, as documented, and the queued one ran under the new daemon. A 0.1.0
    client got exit 4 of its job from the 0.2.0 daemon. What a client checks is the version of `pueue-lib`, which is unchanged.
  - `cargo build`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check`: exit 0. `scripts/q run -g heavy -- cargo test`: task 886 ok
    (exit 0), 119 + 5 + 233 + 3 + 4 passed, none failed.
- 2026-12-27: follow-up of the review: the CI step also fails without `LICENSE` in the package and on a warning about metadata. Its commands, taken from
  `ci.yml` and run with `bash -e`: exit 0 as it is; exit 1 without `LICENSE`, without `repository`, and with an extra file. `cargo test --test docs`: 5 passed.
- 2026-12-27: review approved; its follow-up is in the entry above. Merged: the crate holds only what the build needs, as version 0.2.0, and the CI
  checks it. Rebased on `0652cce`: `cargo build`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check`, `cargo test --no-run`: exit 0.
  `scripts/q run -g heavy -- cargo test` on macOS: task 893 exit 0, 119 + 5 + 233 + 3 + 4 passed. On Linux (`qrun-linux`), clippy and
  `cargo test`: task 894 exit 0, 118 + 5 + 233 + 3 + 4 passed.
