---
title: Have the human publish the first release, then show the install on clean machines
status: open
milestone: 3. Released
priority: P1
area: release
created: 2026-12-26
raised-by: agent
owner: unassigned
branch:
rejections: 0
blocked-by: 2026-12-26-rehearse-the-release.md, 2026-12-26-crates-io-account.md
---

## Problem

`cargo install qrun` and the install script work for others only after the human has published. **No agent pushes the tag, publishes the crate or the
release, or touches a token.**

This ticket is worked in two halves.

## Acceptance criteria

First half, as long as "Answer" is empty:

- [ ] The commit to release is named. The rehearsal holds for it: nothing outside `docs/`, `tickets/` and `STATUS.md` has changed since, or the
      workflows were run again on it and are green.
- [ ] The report is *needs the human*, with a question of at most ten lines: the commit, the steps of `docs/releasing.md` with the commands filled in, and
      that the answer is "done", or what went wrong.

Second half, once the human has answered "done":

- [ ] The workflow that installs from the public addresses is green on a clean macOS runner and in a clean Linux container, with `install.sh` and with
      `cargo install qrun`: install, a first job, the overlap demo.
- [ ] The transcripts are in `milestones/3-released/`, with no private names or home paths, for the review pack ("Shown by" in `ROADMAP.md`).
- [ ] The page on crates.io shows the README with working links.
- [ ] `docs/` no longer speaks of the release as something to come, and says where the version is raised for the next one.
- [ ] `Cargo.toml` on `main` has a version that is not released, such as `0.3.0-dev`, from the first change after the release on. Otherwise a `qrun` built
      from `main` also says `qrun 0.2.0`, and a bug report does not tell the two apart. `scripts/release check-tag` stops a tag that does not
      fit. The scripts of the release are tried with such a version (`scripts/release installer`, `tests/release.rs`).

## Notes

- What lands on `main` after the named commit goes into the next version. The other tickets of the milestone do not hold up this one.

## Log

- 2026-12-26: filed while preparing milestone 3.
- 2026-12-29: criterion on the version of `main` after the release added by the research turn on CLI release practice
  (`docs/research/2026-12-29-what-binds-us-after-the-release.md`, part 4).
