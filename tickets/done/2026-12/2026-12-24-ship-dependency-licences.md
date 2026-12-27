---
title: Ship the licence notices of the crates compiled into qrun
status: done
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
- 2026-12-27: changes asked for by the review.
  - Notices in source files: `scripts/licences` now passes on every comment in the files of a crate with words such as copyright, "licensed under" or "public domain"
    (`scripts/licence-notices.awk`), and fails for a line that is not in `scripts/licence-texts/looked-at.txt`. All lines in the list were read. None names a
    licence that is not in `deny.toml` and puts a duty on qrun. Besides `ring`, `rustls-webpki` and `tracing-subscriber` this adds, among others, `chrono`
    (John Nagle), `gimli` (rust-dwarf), `clap_builder` (vec_map), `yasna` (Fortanix) and `clap_derive`.
  - Checked with a search of its own (`ggrep -rIiE 'copyright|...'` over each crate): of 3131, 3163 and 3167 lines for the two macOS targets and `aarch64` musl, all
    but 3 are in the file word for word, and those 3 are there with another indent.
  - Also found: Rust's own page of licences does not name the notices of `compiler-builtins` and `libm` (musl, FreeBSD, CORE-MATH), which are in each Rust
    program. They now come from the source of the toolchain, so the component `rust-src` is needed, also in the CI job.
  - LLVM's libunwind: its exception waives the notice for parts that a compiler embeds; whether that holds for a linked library and for older parts under the NCSA
    licence is not sure, so the file names it with its texts. Reasons in the decision, 6.
  - `granit-parser` has its texts in the crate, in the hidden directory `.licenses`, which the first version did not search. The copies here are gone.
  - The script names a missing `jq` or `shasum`. "Testing" in `docs/architecture.md` lists what `cargo test` needs.
  - The failure was seen for real: Rust 1.101 in `qrun-linux` has three notices of CORE-MATH that 1.99.1 lacks. The script stopped at them with exit 1 and no output;
    after they were read and added, the step of the workflow made all four files (exit 0, 60 s, 3.4 MB each). A new Rust can turn the CI red that way.
  - The crates in the four files are still those that cargo compiles. The part on crates and musl was the same, byte for byte, on macOS and Linux for the three
    targets that this Mac can do. On this Mac with Rust 1.99.1: 2.4 MB, 140 KB with gzip.
  - Checks: `cargo build`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check`: ok. `cargo test --test licences` (3 passed, also on Linux), `--test docs` (3 passed).
    No Rust code outside `tests/licences.rs` changed, so the whole suite was not run again.
- 2026-12-27: a new Rust no longer turns `main` red. On a push the CI step runs the whole `scripts/licences` with a fixed Rust, 1.101.0, whose notices have been read;
  started by hand it takes the newest. Chosen over leaving the step out on a push, because a changed `Cargo.lock` is then still checked in full on the push that brings it,
  and the script needs no second mode. The step ran in `qrun-linux` with 1.101.0 installed by its own commands: exit 0, 75 s, four files; that toolchain was removed again.
  The choice between the two versions is an expression of GitHub, which was not run. `cargo test --test docs` passed. No Rust code changed.
- 2026-12-27: second review. More words count as a notice: `License:`, `@license`, "licensed as" and "licensed to", "MIT licensed" and the like, GPL, and "(c)" before a name. None
  was left out as a flood. "gpl" counts only as a word, since "eggplant" has it too, and "licensed as above" does not count: about 60 READMEs ask that of contributions.
  39 more lines were read and added to `looked-at.txt`, none a new duty. `tests/licences.rs` tests each form. In `qrun-linux`, Rust 1.101: all four files, exit 0,
  3.4 to 3.5 MB. `cargo test --test licences` (3 passed, here and there), `--test docs` (3 passed), clippy and fmt: ok.
- 2026-12-27, merger: closed. `scripts/licences` writes the licence notices of the crates compiled into qrun, and CI runs it. The review verdict was approve, with the changes asked for made. Checked on all four branches stacked on `main`: `cargo build`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check` and `cargo test --no-run` exit 0 at each step; on the top, `scripts/q run -g heavy -- cargo test` exit 0 (task 883, integration 231 passed) and on Linux (OrbStack) clippy and `cargo test` exit 0 (task 884, integration 233 passed).
