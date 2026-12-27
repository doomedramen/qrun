---
title: Build and test the four release binaries on GitHub, into a draft release
status: open
milestone: 3. Released
priority: P1
area: release
created: 2026-12-24
raised-by: agent
owner: unassigned
branch:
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
- [ ] The licence texts come from `scripts/licences TARGET`, run for each target with the toolchain of the build. It needs `rustup component add rust-src`. `cargo-deny --locked check advisories`
      passes before anything is built; until this workflow exists, that check runs only when `ci.yml` is started by hand.
- [ ] `docs/architecture.md` ("CI") describes the workflow.

## Notes

- Findings: `docs/research/2026-12-24-release-path.md`, part 3, and `docs/research/2026-12-25-released-build-against-the-tested-one.md`, part 2. The second
  names a free runner for each target (`ubuntu-24.04`, `ubuntu-24.04-arm`, `macos-latest`, `macos-15-intel`), so nothing needs `cross` or
  emulation. Check that they still exist.
- Build the Linux binaries on Linux: `ring` needs a C compiler for the target. `musl-tools` has `musl-gcc`; for `aarch64`
  it probably has to be named: `CC_aarch64_unknown_linux_musl=musl-gcc`.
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
