---
title: Ship the licence notices of the crates compiled into qrun
status: review
milestone: 3. Released
priority: P1
area: release
created: 2026-12-24
raised-by: agent
owner: loop-implementer
branch: 2026-12-24-ship-dependency-licences
rejections: 0
---

## Problem

With pueue's daemon built in, a qrun binary holds about 200 crates of other people
(`docs/research/2026-12-24-built-in-daemon-proof.md`, "The cost"). Their licences ask for
their notices to go along with a binary. One, `option-ext` 0.2.0, is MPL-2.0: whoever
hands out a binary has to say where its source can be found. Nothing does that today.

## Acceptance criteria

- [x] One command makes a file with the licence texts of the crates in a binary, and with a line on where the source of each MPL-2.0
      crate is. The release workflow will put it into each archive (`2026-12-24-release-binaries.md`).
- [x] A check in CI fails when a dependency has a licence outside an agreed list. The
      list is recorded in `docs/decisions/`.
- [x] A check fails on a known security hole in a dependency (`cargo deny check advisories`), before a release and not on each push: a
      new notice would turn `main` red without a change here. An
      exception is written down with its reason. One is needed from the start: `chrono` is unmaintained
      (RUSTSEC-2026-0543), and pueue's own types are built on it.
- [x] Every install instruction for `cargo install` says `--locked`, so that people get the versions that
      were tested.

## Notes

`cargo tree -i option-ext` shows the way in: `pueue-lib`, `shellexpand`, `dirs`,
`dirs-sys`. `cargo-about` and `cargo-deny` are the usual tools. For licences neither was tried.

For the last two criteria: `docs/research/2026-12-24-pueue-boundary.md`, part 4. `cargo-deny` ran there
without a config file.

## Log

- 2026-12-24: filed while proving the built-in daemon.
- 2026-12-24: criteria on security holes and `--locked` added by the research turn on the pueue boundary.
- 2026-12-26: checked while preparing milestone 3: P1, because no binary may be handed out without the notices, and `2026-12-24-release-binaries.md`
  waits for it. `2026-12-24-built-in-daemon.md` is done. The file is made here and packed there.
- 2026-12-26: implemented. Decision `docs/decisions/2026-12-26-licences-that-a-dependency-may-have.md` (to review), docs in `docs/architecture.md`
  ("Licences", "Known security holes", "CI").
  - `scripts/licences TARGET > FILE` makes the file. On this Mac: exit 0 for `aarch64-apple-darwin`, `x86_64-apple-darwin` and
    `aarch64-unknown-linux-musl` (2.0 MB, 79 KB with gzip). `x86_64-unknown-linux-musl` ended with exit 1 because that target is not
    installed here, and named it. In the machine `qrun-linux` (Ubuntu, Rust 1.101) the step of the workflow made all four in 41 s, downloads included.
  - The crates that each file lists as in the binary are the same as those that cargo compiles for that target
    (`cargo +nightly build --release --target T --unit-graph -Z unstable-options`, compared with `diff`): 162, 164, 155 and 157 crates.
  - Eight crates come without all of their texts: `pueue`, six of `objc2`'s, and `granit-parser`, whose `LICENSE` only points to files that are not in
    the crate. They were taken from the repositories. `objc2` had none at these versions; the text was added there on 2026-03-18.
    The standard library of Rust and musl are in each binary too, so their texts are in the file.
  - `cargo-about` 0.9.3 was tried and not taken: with `--fail` it ended with exit 0 and filled the gaps with "Copyright (c) <year> <copyright holders>".
  - `cargo-deny` 0.22.3 `--locked check licenses`: ok. Exit 4 without any one of the six licences on the list.
    `--locked check advisories`: ok, and exit 1 for RUSTSEC-2026-0543 without the exception. The CI runs it only when started by hand.
  - CI: the new job was not run on GitHub. Its commands ran here, but with cargo-deny built by `cargo install`: the archive for Linux was not
    downloaded. The step that installs it ran with a stand-in archive, and stops at a wrong checksum. The checksum in the workflow is the one GitHub
    and the `.sha256` file of the release both give.
  - For `2026-12-24-release-binaries.md`: the release workflow has to run `scripts/licences` for each target, with the toolchain of the build, and
    `cargo-deny --locked check advisories` before it builds.
  - `--locked` is in the README and in `docs/knowledge.md`. The goal of the milestone in `ROADMAP.md` names `cargo install qrun` without it and is left as it is.
  - Checks: `cargo build` ok; `scripts/q run -g heavy -- cargo test`: exit 0, 116 + 3 + 224 + 2 + 4 passed (task 838); `cargo clippy --all-targets -- -D warnings` and
    `cargo fmt --check`: ok. After that only a comment in `scripts/licences` changed; `cargo test --test licences --test docs` passed again.
