---
title: Build and test the four release binaries on GitHub, into a draft release
status: in-progress
milestone: 3. Released
priority: P1
area: release
created: 2026-12-24
raised-by: agent
owner: loop-implementer
branch: 2026-12-24-release-binaries
rejections: 0
blocked-by: 2026-12-24-ship-dependency-licences.md, 2026-12-25-static-build-does-not-know-every-user.md
---

## Problem

The milestone asks for prebuilt binaries that install in one command. Nothing builds them yet. What installs them is
`2026-12-26-install-script.md`.

## Acceptance criteria

Decided in `docs/decisions/2026-12-26-how-the-first-release-is-made.md`, 4 and 5.

- [ ] A workflow builds `aarch64` and `x86_64` for `apple-darwin` and `unknown-linux-musl`, each as an archive with the binary, `LICENSE`, the
      licence texts of the dependencies and a checksum. The names of the archives have the version and the target.
- [ ] On a tag `v*` it puts them into a draft release, and only then has a job the right to write to the repository. It fails if the tag is
      not the version in `Cargo.toml`. It publishes nothing.
- [ ] Started by hand, or by a push to `main` that changes it, it does the same without the draft and keeps the files with the run.
- [ ] Before the draft is made, each of the four binaries has run a job on a runner of its own kind, and at least one Linux and
      one macOS binary has passed the overlap demo. The test suite has passed on a musl build.
- [ ] The Linux binaries run on a system without glibc (Alpine) and on an old one with it.
- [ ] Shown before the merge, because nothing is pushed from a branch: a musl build in the Linux machine with the suite on it, and the steps of the workflow
      by hand on macOS. The first run on GitHub comes with the merge. The log says so, and `2026-12-26-rehearse-the-release.md` needs a green one.
- [ ] The version of Rust is written in the workflow, so that the run for the tag builds what the rehearsal built. Raising it is a change like any other.
- [ ] The draft is made last, with all its files at once. A second run for the same tag, also after an upload that failed, leaves one complete draft. It never
      touches a release that is published.
- [ ] It uses only actions of GitHub itself, each named by its full commit, and no cache.
- [ ] The licence texts come from `scripts/licences TARGET`, run for each target with the toolchain of the build. It needs `rustup component add rust-src`. `cargo-deny --locked check advisories`
      passes before anything is built; until this workflow exists, that check runs only when `ci.yml` is started by hand.
- [ ] `docs/architecture.md` ("CI") describes the workflow.

## Notes

- Findings: `docs/research/2026-12-24-release-path.md`, part 3, and `docs/research/2026-12-25-released-build-against-the-tested-one.md`, part 2. The second
  names a free runner for each target (`ubuntu-24.04`, `ubuntu-24.04-arm`, `macos-latest`, `macos-15-intel`), so nothing needs `cross` or
  emulation. Check that they still exist.
- Build the Linux binaries on Linux: `ring` needs a C compiler for the target. The ordinary `gcc` does, without `musl-tools`:
  `CC_aarch64_unknown_linux_musl=gcc cargo build --release --locked --target aarch64-unknown-linux-musl` worked in the Linux machine. `x86_64` was not tried.
- `gh release create --draft TAG FILES` does not look for an older draft, and leaves a half-filled one if an upload fails (`docs/research/2026-12-27-a-strangers-first-install.md`, part 3).
- With usual names for the archives, tools such as `mise` (`mise use github:OWNER/REPO`) and `cargo binstall` find them by themselves. Not tried.
- Limits for the Linux machine: `.loop/local.md`.
- An agent makes no account, no token, no tag and no public release.

## Log

- 2026-12-24: filed by the research turn on CLI release practice.
- 2026-12-25: sharpened by the second research turn on CLI release practice: runners, the suite on musl, the
  checksum, Rosetta, the cure for exit 137.
- 2026-12-26: split while preparing milestone 3. The script and what the README says about installing went to
  `2026-12-26-install-script.md`, the steps of the human to `2026-12-26-rehearse-the-release.md`. The choice between `dist` and a workflow by
  hand is made. It no longer waits for the crate, which it does not need, but for the licence texts.
- 2026-12-26: the criterion on `scripts/licences` and the advisories added, from the work on `2026-12-24-ship-dependency-licences.md`.
- 2026-12-27: `rust-src` added: `scripts/licences` reads the notices in the source of Rust itself. A new Rust release can make it stop until somebody has read
  its new notices; the message says what to do.
- 2026-12-27: criteria on a fixed Rust, on one complete draft and on the actions added, and the note on `musl-gcc` corrected, by the research turn on CLI release practice
  (`docs/research/2026-12-27-a-strangers-first-install.md`, parts 2 and 3). The suite passed on a static ARM build of 42af1a8 in the Linux machine:
  363 tests, task 900.
