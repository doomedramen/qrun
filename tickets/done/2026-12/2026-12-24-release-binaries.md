---
title: Build and test the four release binaries on GitHub, into a draft release
status: done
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

- [x] A workflow builds `aarch64` and `x86_64` for `apple-darwin` and `unknown-linux-musl`, each as an archive with the binary, `LICENSE`, the
      licence texts of the dependencies and a checksum. The names of the archives have the version and the target.
- [x] On a tag `v*` it puts them into a draft release, and only then has a job the right to write to the repository. It fails if the tag is
      not the version in `Cargo.toml`. It publishes nothing.
- [x] Started by hand, or by a push to `main` that changes it, it does the same without the draft and keeps the files with the run.
- [x] Before the draft is made, each of the four binaries has run a job on a runner of its own kind, and at least one Linux and
      one macOS binary has passed the overlap demo. The test suite has passed on a musl build.
- [x] The Linux binaries run on a system without glibc (Alpine) and on an old one with it.
- [x] Shown before the merge, because nothing is pushed from a branch: a musl build in the Linux machine with the suite on it, and the steps of the workflow
      by hand on macOS. The first run on GitHub comes with the merge. The log says so, and `2026-12-26-rehearse-the-release.md` needs a green one.
- [x] The version of Rust is written in the workflow, so that the run for the tag builds what the rehearsal built. Raising it is a change like any other.
- [x] The draft is made last, with all its files at once. A second run for the same tag, also after an upload that failed, leaves one complete draft. It never
      touches a release that is published.
- [x] It uses only actions of GitHub itself, each named by its full commit, and no cache.
- [x] The licence texts come from `scripts/licences TARGET`, run for each target with the toolchain of the build. It needs `rustup component add rust-src`. `cargo-deny --locked check advisories`
      passes before anything is built; until this workflow exists, that check runs only when `ci.yml` is started by hand.
- [x] `docs/architecture.md` ("CI") describes the workflow.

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
- 2026-12-27: done on the branch: `.github/workflows/release.yml`, its steps in `scripts/release`, `tests/release.rs` for the draft, and "The release workflow" in
  `docs/architecture.md`, with the names of the archives and what is in them. The step that fetches cargo-deny moved word for word from `ci.yml` to `scripts/install-cargo-deny`, which both
  workflows use. Nothing was pushed, and no run, tag, draft or release was made.
  - Read on GitHub today with `gh api`: the four runners are in the list of images, and `macos-latest` is `macos-26` there, which the workflow names, so that it does not change by itself. The commits
    of the tags: checkout v7.0.1 `3d3c42e5`, upload-artifact v7.0.2 `cf430e03`, download-artifact v8.0.2 `9000827c`, each the newest release. The documentation says that paths are not looked at when a
    tag is pushed. `gh` 2.106 `release create --draft` still neither looks for an older draft nor removes a half-filled one.
  - By hand on the Mac (Rust 1.99.1, not the 1.101.0 of the workflow): `scripts/release build` for both Mac targets, exit 0 (task 945, 2 min 21 s). `scripts/release try` with each: the job's exit 7 came
    back, `x86_64` under Rosetta. `scripts/release demo` with the `aarch64` one: the direct runs overlapped, those through qrun did not (task 952).
  - By hand in the Linux machine (arm64, Rust 1.101.0), at c232c1f: `build`, `try` and `demo` for `aarch64-unknown-linux-musl`: exit 0, 1 min 6 s (task 948). `try ARCHIVE alpine:3` and
    `try ARCHIVE ubuntu:16.04` (glibc 2.23): exit 0. `scripts/release suite aarch64-unknown-linux-musl`: exit 0, 390 tests (task 949).
  - `try` ends with exit 1 for an archive that is damaged, lacks `LICENSE`, or has a `qrun` that returns another exit code than the job.
  - The draft, with a stand-in for `gh`: a failed upload leaves none, the next run one with 8 files, the drafts and releases of other tags stay. A published release, a wrong or moved tag, a damaged or missing
    archive: nothing is changed. Without the clean-up, or without the check for a published release, the tests fail. The filters for the list of releases were also run by the real `gh`, only reading, on a
    public repository.
  - `scripts/install-cargo-deny` ran with a stand-in for `curl`: wrong checksum exit 1, right one prints the folder. `cargo-deny --locked check advisories` on the Mac: `advisories ok`.
  - Checks on macOS: `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check`: clean. `gtimeout 600 sh -c "scripts/release demo ... && cargo test"` in the queue: exit 0, 390 tests (task 952).
    `actionlint` 1.7.12, from an image that was on the machine, without network: nothing about `release.yml`; one remark about a line of `ci.yml` that is as it was and is meant so.
  - Never run: anything on GitHub, so also the two actions for the files of a run, the rights of the token and the draft itself; the `x86_64` Linux build; both Mac builds with 1.101.0. The push of the
    merge starts the workflow and shows all of it but the draft, which only a pushed tag does.
  - For `2026-12-26-install-script.md`: `draft` in `scripts/release` names the files of a release, and refuses a draft with any other, so `install.sh` has to be added there, and to `paths` in the workflow. A text that
    somebody writes into a draft is lost when the workflow runs again for the tag (for `2026-12-26-rehearse-the-release.md`).
- 2026-12-27: review approved, with two additions of wording, both made: what to do about "not acquired by Runner" in `docs/architecture.md`, and a criterion in
  `2026-12-26-rehearse-the-release.md` on publishing only when no run for the tag is queued or running. The note on `install.sh` is now in `2026-12-26-install-script.md` too.
  - The reviewer ran the `x86_64` Linux build for the first time, in a container with Rust 1.101.0: `build`, `try` and `demo` exit 0 (task 967), and the archive on `alpine:3` and `ubuntu:16.04`. So of what
    the entry above calls never run, that build is done.
- 2026-12-27 (merger): merged. A workflow and `scripts/release` build, try and draft the four release binaries. Review: approved, with the additions it
  asked for made. Checks at ca62f93: `cargo build`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check` exit 0;
  `scripts/q run -g heavy -- gtimeout 600 cargo test` on macOS, task 1000, exit 0; clippy and `cargo test` in `qrun-linux`, task 1001, exit 0.
  The push of the merge starts the workflow on GitHub for the first time; its run has not been looked at.
