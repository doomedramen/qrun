---
title: Run the checks on GitHub for macOS and Linux
status: done
milestone: 2. Hardened
priority: P1
area: release
created: 2026-12-24
raised-by: agent
owner: loop-implementer
branch: 2026-12-24-ci-on-github
rejections: 0
---

## Problem

The milestone asks for a CI on GitHub that runs build, tests, clippy and fmt on macOS and Linux. There
is no workflow. Nothing of qrun has ever been built or run on Linux, so the first run is also the first
evidence about it.

## Acceptance criteria

- [x] `.github/workflows/ci.yml` runs on each push to `main`, on pull requests, and by hand
      (`workflow_dispatch`). It runs the `build`, `test` and `lint` commands of `.loop/config.toml` as
      they stand there.
- [x] Three jobs run the tests: macOS; Ubuntu where a systemd user manager answers; Ubuntu where none
      does. Each Linux job first checks that it has the case it is named after, and fails if not.
- [x] No test runs as root, where files without permission can be read all the same.
- [x] The workflow has `permissions: contents: read`, uses no secret and no action other than GitHub's
      own, and each job has a time limit.
- [x] `Cargo.toml` states `rust-version` as `docs/architecture.md` ("Stack") does, and one job checks
      that the crate compiles with that version.
- [x] The crate compiles for Linux as far as this Mac can show it. The log says what was tried and how
      far it got: `cargo check --target x86_64-unknown-linux-gnu` (the target is installed; `ring`, a
      dependency, needs a C compiler for it).
- [x] No test and no check is skipped or allowed to fail to get a green run. A test for one system only
      is marked as such in the code (`cfg`), as the launchd tests are.
- [x] `docs/architecture.md` ("Testing") describes the CI and how an agent reads it: `gh run list
      --branch main`, `gh run view ID --log-failed`.

## Notes

- Checked on 2026-12-24: the repository is public, Actions are enabled, and the `gh` login on this
  machine may push workflows.
- The workflow runs for the first time when the merger pushes `main`. The Linux jobs may well be red
  then. That is expected and is the work of `2026-12-24-suite-passes-on-linux.md`; do not push a branch
  to try it out, unless `2026-12-24-how-agents-run-linux.md` was answered with that.
- On Ubuntu runners a user manager may need `sudo loginctl enable-linger "$USER"` and
  `XDG_RUNTIME_DIR=/run/user/UID`. From memory, not checked. Without `XDG_RUNTIME_DIR`, `systemctl
  --user` should not answer.
- Keep `cargo test` as one command for all systems. The queue is not needed there: one job, one machine.

## Log

- 2026-12-24: filed in the plan of milestone 2.
- 2026-12-24 (implementer): added `.github/workflows/ci.yml`, `rust-version = "1.89"` in `Cargo.toml`,
  and "CI" under "Testing" in `docs/architecture.md`.
  - **Not run yet: the workflow itself.** Nothing was pushed. The boxes about the jobs are ticked for
    what the file says. Checked here: it parses as YAML, and `bash -n` accepts each script in it. No
    `actionlint` on this machine.
  - Checked on GitHub: `actions/checkout` is at v7. The images behind `ubuntu-latest` (26.04) and
    `macos-latest` (26) have Rust 1.100.1 with clippy and rustfmt; the Ubuntu one has `jq`. The Ubuntu
    image turns lingering on for its user and sets `XDG_RUNTIME_DIR` in `/etc/environment`
    (`images/ubuntu/assets/post-gen/systemd-linger.sh`, issue 14649 of `actions/runner-images`). So
    the job without a user manager stops it, rather than only unsetting the variable. If the runner
    itself turned out to live under that manager, this step would end the job; not checked.
  - Linux from this Mac: `cargo check --target x86_64-unknown-linux-gnu` stops in the build script of
    `ring`: `failed to find tool "x86_64-linux-gnu-gcc"`. With Apple's clang as the C compiler it stops at
    `'assert.h' file not found`. With clang and four stand-in headers in a scratch folder (`assert.h`,
    `string.h`, `stdlib.h`, `stdio.h`), `cargo check --all-targets --target x86_64-unknown-linux-gnu` and
    `cargo clippy --all-targets --target x86_64-unknown-linux-gnu -- -D warnings` exit 0. That checks
    the types of all Rust code for Linux, tests included. Nothing was linked or run, and ring's C code
    was not really checked.
  - Rust 1.89 is not installed here, so `cargo +1.89 check` was not run. No dependency states a newer
    `rust-version` than 1.89 (`cargo metadata --locked`), and clippy's `incompatible_msrv` is quiet for
    macOS and Linux.
  - Checks: `cargo build` exit 0. `scripts/q run -g heavy -- cargo test` exit 0 in 32 s, no test failed
    or ignored. `cargo clippy --all-targets -- -D warnings` exit 0, also with Rust 1.100, the version of
    the runners. `cargo fmt --check` exit 0.
  - No test was changed, skipped or marked for one system.
- 2026-12-24: closed. Review verdict: approve, no follow-ups. Added the CI workflow (macOS and two
  Linux cases, plus the oldest supported Rust) and `rust-version`. On the branch rebased onto `main`:
  `cargo build`, `scripts/q run -g heavy -- cargo test` (qrun task 61 exit 0),
  `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check` all passed. The workflow itself
  had not run when this was closed; the push of this merge starts it for the first time.
