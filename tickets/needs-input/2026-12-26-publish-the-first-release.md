---
title: Have the human publish the first release, then show the install on clean machines
status: needs-input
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

- [x] The commit to release is named. The rehearsal holds for it: nothing outside `docs/`, `tickets/` and `STATUS.md` has changed since, or the
      workflows were run again on it and are green.
- [x] The report is *needs the human*, with a question of at most ten lines: the commit, the steps of `docs/releasing.md` with the commands filled in, and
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

## Question

Please publish qrun 0.2.0. The commit is `d3734411d352605d10b24b9326ab4567b3e301d7`, which is not the newest on `main`. `docs/releasing.md` on `main` has each step in full, and what to do if one fails.
Stop at the first command that fails: a published crate cannot be taken back.

1. The tag, before 16:00 UTC, in your checkout: `git fetch origin`, `git tag v0.2.0 d3734411d352605d10b24b9326ab4567b3e301d7`, `git push origin v0.2.0`. After about 15 minutes
   `gh run list --workflow release.yml --branch v0.2.0` lists the run. Put the number from its column `ID` in the place of RUN: `scripts/ci look RUN; echo "exit $?"` has to say `exit 0`
   (`exit 4`: look again in 5 minutes).
2. The crate, in a new folder: `git clone --branch v0.2.0 https://github.com/doomedramen/qrun.git qrun-0.2.0`, `cd qrun-0.2.0`, `scripts/release check-draft v0.2.0`, `cargo publish --dry-run --locked`.
   Make the token (<https://crates.io/settings/tokens/new>, shortest expiration, only `publish-new`, crate `qrun`), then `cargo login`, `cargo publish --locked`, `cargo logout`, and delete the token.
3. The draft, right after that in the same folder: `scripts/release check-draft v0.2.0`, then `gh release edit v0.2.0 --draft=false --latest`.

Answer "done", or the step that went wrong and the last lines it printed.

## Answer

## Notes

- What lands on `main` after the named commit goes into the next version. The other tickets of the milestone do not hold up this one.

## Log

- 2026-12-26: filed while preparing milestone 3.
- 2026-12-29: criterion on the version of `main` after the release added by the research turn on CLI release practice
  (`docs/research/2026-12-29-what-binds-us-after-the-release.md`, part 4).
- 2026-12-31 (implementer of the rehearsal, first half): the question is above. The commit is d373441, on which Release 52885812317, CI 52885812190 and Try a release 52887907222 are green. It is named by its number, so
  nothing in it can have changed since; why not the head of `main` is in the log of `2026-12-26-rehearse-the-release.md`. **Before the question goes to the human**, one thing is to be seen there: the crate built without `--locked` on a clean Mac.
- 2026-12-31 (orchestrator): the first half is done, the question waits for the human. The rehearsal holds for d373441: its `Release`, `CI` and `Try a release` runs are green, and what came after it changes neither the crate nor the binaries.
