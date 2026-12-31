---
title: Rehearse the release from end to end, and write down the steps for the human
status: in-progress
milestone: 3. Released
priority: P1
area: release
created: 2026-12-26
raised-by: agent
owner: loop-implementer
branch: 2026-12-26-rehearse-the-release
rejections: 0
blocked-by: 2026-12-24-crate-holds-only-the-crate.md, 2026-12-26-install-script.md, 2026-12-26-readme-for-a-newcomer.md, 2026-12-26-keep-the-name-qrun.md, 2026-12-27-a-wait-that-outlives-an-upgrade-on-linux.md, 2026-12-28-block-looks-for-jobs-in-a-status-without-ids.md, 2026-12-28-a-test-gives-up-before-its-job-has-started.md, 2026-12-29-variable-with-a-space-is-not-set.md, 2026-12-29-saved-logs-can-be-read-by-other-users.md, 2026-12-29-a-script-on-standard-input-never-runs.md, 2026-12-29-pruning-deletes-files-that-qrun-did-not-write.md, 2026-12-29-daemon-of-a-system-service-dies-with-it.md, 2026-12-29-hidden-proc-lets-a-cancelled-job-go-on.md, 2026-12-29-a-run-that-gives-up-does-not-say-that-its-job-goes-on.md, 2026-12-29-a-full-disk-hides-the-result-of-a-job.md, 2026-12-29-daemon-writes-into-a-folder-that-took-its-place.md, 2026-12-29-an-empty-secret-closes-the-queue-for-good.md, 2026-12-29-other-users-can-get-into-the-queue.md, 2026-12-29-a-colour-code-after-a-carriage-return-hides-the-line.md, 2026-12-29-the-installers-advice-does-not-make-the-command-found.md, 2026-12-29-what-the-docs-for-users-leave-out.md, 2026-12-29-a-slow-start-of-any-program-silences-the-daemon.md, 2026-12-29-what-the-docs-say-about-harnesses.md, 2026-12-29-exit-code-2-or-125-without-a-daemon.md, 2026-12-29-containers-that-share-a-queue-overlap.md, 2026-12-30-no-script-can-log-the-user-out.md, 2026-12-30-the-readmes-comparison-hides-a-failure.md, 2026-12-30-the-attached-note-is-not-true.md, 2026-12-30-a-red-ci-on-main-means-a-fault.md, 2026-12-30-a-daemon-stays-outside-the-login-session.md, 2026-12-29-a-script-larger-than-the-pipe-still-ends-ok.md, 2026-12-29-error-lines-that-do-not-name-the-cure.md, 2026-12-29-errors-send-an-agent-to-a-status-without-ids.md, 2026-12-29-foreign-folders-in-the-daemons-jobs-are-deleted.md, 2026-12-29-help-leaves-arguments-without-a-word.md, 2026-12-29-the-installer-does-not-know-zdotdir.md, 2026-12-30-a-desktop-short-of-memory-ends-every-running-job.md, 2026-12-30-a-jobs-environment-is-written-to-disk.md, 2026-12-30-what-stands-behind-the-command-is-not-queued.md
---

## Problem

A version on crates.io can never be replaced, and the human does the last steps alone. So everything before them has to have been done once, and the
steps have to be written so that nobody has to think on the day.

## Acceptance criteria

- [ ] `docs/releasing.md` has the steps for a release, each with its command and what it should print, and says who does it. The human's:
      1. push the tag `v0.2.0` on the commit that was rehearsed, and wait for the workflow;
      2. in a fresh clone of that tag: `cargo publish --dry-run --locked`, make a token on crates.io that may publish new crates and nothing else and
         ends soon, `cargo login`, `cargo publish --locked`, `cargo logout`, delete the token;
      3. publish the draft release.
- [ ] It says what to do when a step fails, for each of the three: what is public by then and what is not. A bad version is yanked and followed by a new
      number, never replaced. The table in `docs/research/2026-12-27-a-strangers-first-install.md`, part 4, says what can be taken back.
- [ ] Before the human publishes the draft, a command shows that it is the only one for the tag and has all its files.
- [ ] `docs/releasing.md` says: publish the draft only when no run of the release workflow for the tag is queued or running. (A run that lists and then deletes
      drafts would delete one that is published in that second.)
- [ ] It says what a later version needs, and that crates.io can take later ones from the workflow without a token, if the human ever wants that.
- [ ] For a later version it also has the steps, with commands, to try it against the last released binary in one `QRUN_HOME`, in both directions: a newer command with the older
      daemon, an older command with the newer one, and a daemon of each that takes over a queue file of the other with a job in it. It says when to do that (at least when the
      pin of pueue, a file in qrun's folders or a request to the daemon changes) and that `SPOKEN` in `src/pueue.rs` keeps the older versions that still fit.
- [ ] "Two versions at once" in `docs/architecture.md` names all that a later version has to keep: also the eight rows of the table in
      `docs/research/2026-12-27-what-0-2-0-fixes-for-good.md`, part 4, each checked against the code. `docs/releasing.md` links to it.
- [ ] The release workflow was run by hand on `main` and is green. Its files were installed with `install.sh` on a clean macOS runner and in a clean Linux
      container, without Rust. In each, a first job ran, and `scripts/overlap-demo.sh` passed with the installed `qrun`.
- [ ] On the macOS runner, a `qrun` with the quarantine mark of a browser download was started under a time limit, and the log says what happened. The README
      agrees with it.
- [ ] The same on both from the packaged crate (`cargo package`), built with and without `--locked`.
- [ ] A workflow that is started by hand does this again with the public addresses, for `2026-12-26-publish-the-first-release.md`.
- [ ] The text of the draft release is written: what qrun is, how to install it, what it runs on. No list of commits.
- [ ] The repository is public with the MIT licence, seen without a login. A search of what a visitor sees finds no private names or
      home paths of a real person, and no secrets.
- [ ] No tag was pushed, and nothing was published, by an agent.

## Notes

- `docs/decisions/2026-12-26-how-the-first-release-is-made.md`, 5, 6 and 8.
- The demo keeps every core busy for about 20 seconds and brings its own daemon. On this Mac it is a heavy command.
- On 2026-12-26 GitHub showed the repository as public, with the MIT licence and no release.
- `docs/releasing.md` goes into the map in `docs/README.md`.

## Log

- 2026-12-26: filed while preparing milestone 3.
- 2026-12-27: criteria on the draft's files and on a quarantined binary added by the research turn on CLI release practice.
- 2026-12-27: criteria on trying two versions and on what a later version has to keep added by the research turn on the pueue boundary.
- 2026-12-27 (orchestrator): before the release, because an installed 0.2.0 can never be mended in this.
- 2026-12-29: the P1 and P2 tickets of the bug hunt (`docs/research/2026-12-29-bug-hunt-before-the-first-release.md`) added to `blocked-by`.
- 2026-12-30: `docs/releasing.md` also has to say what the human does while GitHub has no Mac for the run of the tag: wait, or `gh run rerun ID --failed`
  ("The release workflow" in `docs/architecture.md`), and to push the tag before 16:00 UTC. From `2026-12-30-a-red-ci-on-main-means-a-fault.md`.
