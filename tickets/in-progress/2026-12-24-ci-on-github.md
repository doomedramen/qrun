---
title: Run the checks on GitHub for macOS and Linux
status: in-progress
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

- [ ] `.github/workflows/ci.yml` runs on each push to `main`, on pull requests, and by hand
      (`workflow_dispatch`). It runs the `build`, `test` and `lint` commands of `.loop/config.toml` as
      they stand there.
- [ ] Three jobs run the tests: macOS; Ubuntu where a systemd user manager answers; Ubuntu where none
      does. Each Linux job first checks that it has the case it is named after, and fails if not.
- [ ] No test runs as root, where files without permission can be read all the same.
- [ ] The workflow has `permissions: contents: read`, uses no secret and no action other than GitHub's
      own, and each job has a time limit.
- [ ] `Cargo.toml` states `rust-version` as `docs/architecture.md` ("Stack") does, and one job checks
      that the crate compiles with that version.
- [ ] The crate compiles for Linux as far as this Mac can show it. The log says what was tried and how
      far it got: `cargo check --target x86_64-unknown-linux-gnu` (the target is installed; `ring`, a
      dependency, needs a C compiler for it).
- [ ] No test and no check is skipped or allowed to fail to get a green run. A test for one system only
      is marked as such in the code (`cfg`), as the launchd tests are.
- [ ] `docs/architecture.md` ("Testing") describes the CI and how an agent reads it: `gh run list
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
