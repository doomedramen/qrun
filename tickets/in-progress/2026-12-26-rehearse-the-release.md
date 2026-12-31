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

- [x] `docs/releasing.md` has the steps for a release, each with its command and what it should print, and says who does it. The human's:
      1. push the tag `v0.2.0` on the commit that was rehearsed, and wait for the workflow;
      2. in a fresh clone of that tag: `cargo publish --dry-run --locked`, make a token on crates.io that may publish new crates and nothing else and
         ends soon, `cargo login`, `cargo publish --locked`, `cargo logout`, delete the token;
      3. publish the draft release.
- [x] It says what to do when a step fails, for each of the three: what is public by then and what is not. A bad version is yanked and followed by a new
      number, never replaced. The table in `docs/research/2026-12-27-a-strangers-first-install.md`, part 4, says what can be taken back.
- [x] Before the human publishes the draft, a command shows that it is the only one for the tag and has all its files.
- [x] `docs/releasing.md` says: publish the draft only when no run of the release workflow for the tag is queued or running. (A run that lists and then deletes
      drafts would delete one that is published in that second.)
- [x] It says what a later version needs, and that crates.io can take later ones from the workflow without a token, if the human ever wants that.
- [x] For a later version it also has the steps, with commands, to try it against the last released binary in one `QRUN_HOME`, in both directions: a newer command with the older
      daemon, an older command with the newer one, and a daemon of each that takes over a queue file of the other with a job in it. It says when to do that (at least when the
      pin of pueue, a file in qrun's folders or a request to the daemon changes) and that `SPOKEN` in `src/pueue.rs` keeps the older versions that still fit.
- [x] "Two versions at once" in `docs/architecture.md` names all that a later version has to keep: also the eight rows of the table in
      `docs/research/2026-12-27-what-0-2-0-fixes-for-good.md`, part 4, each checked against the code. `docs/releasing.md` links to it.
- [ ] The release workflow was run by hand on `main` and is green. Its files were installed with `install.sh` on a clean macOS runner and in a clean Linux
      container, without Rust. In each, a first job ran, and `scripts/overlap-demo.sh` passed with the installed `qrun`.
- [ ] On the macOS runner, a `qrun` with the quarantine mark of a browser download was started under a time limit, and the log says what happened. The README
      agrees with it.
- [ ] The same on both from the packaged crate (`cargo package`), built with and without `--locked`.
- [ ] A workflow that is started by hand does this again with the public addresses, for `2026-12-26-publish-the-first-release.md`.
- [x] The text of the draft release is written: what qrun is, how to install it, what it runs on. No list of commits.
- [x] The repository is public with the MIT licence, seen without a login. A search of what a visitor sees finds no private names or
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
- 2026-12-31 (implementer, first half): written and tried on this Mac and in containers. Nothing was started, tagged or published on GitHub.
  - **What is new.** `docs/releasing.md`; `.github/workflows/try-release.yml`; in `scripts/release` the steps `check-draft`, `two-versions`, `clean-install`, `clean-cargo` and `quarantine`; the text of
    the draft in `scripts/release-notes.md`, which `draft` fills in; "Two versions at once" as a table, and "Trying a release", in `docs/architecture.md`. `repeat.yml` also looks after the new workflow.
  - **"Two versions at once", against the code of today.** All eight rows of the research table hold and are in it, one with exit 125 in the place of 2. New: the form of `QRUN_FOLDER`; the file `session`, by which a command says
    that the daemon ends after 20 seconds; and that a daemon sees by `last-id` and the lock whether it may end.
  - **Tried**, with the files of the green run 52801663143 of `Release`, which is older than this branch (`FILES` is the folder with its nine files):

    | Command | Result |
    |---|---|
    | `scripts/release clean-install FILES debian:stable-slim` | exit 0 in 25 s: installed, a job, the demo |
    | `cargo package --locked` | exit 0 in 59 s |
    | `scripts/release clean-cargo CRATE` on this Mac, with a home and a queue in a scratch folder | exit 0 in 2 min 28 s: with `--locked`, then without (`thiserror` 2.0.24 and 2.0.27), each with a job and the demo |
    | `scripts/release clean-cargo CRATE rust:slim` | exit 0 in 1 min 2 s, the same |
    | `scripts/release two-versions OLD NEW`, on macOS with the `qrun` from before the last merge and this one | exit 0 in 10 s, both directions |
    | the same on `qrun-linux` with systemd, with one build under two names | exit 0. It shows the script, not two versions |
    | `scripts/release try` and `try-installer`, on this Mac and in a container | exit 0, all four |
    | `clean-install 0.2.0` and `clean-cargo 0.2.0`, which are not public yet | they fail, as they should |
    | `scripts/release check-draft v0.2.0` against GitHub | `there is no draft for v0.2.0` |
    | `cargo publish --dry-run --locked` | exit 0 in 5 s |
    | `actionlint` on both workflows | exit 0 |

  - **Not tried here**: `quarantine` with a real mark, because the dialog would open on the human's screen. Its logic ran with stand-ins for `xattr` and `spctl`, also with a program that does not start: it gives up after 60 s.
    `clean-install` on a Mac: only the runner shows it. `check-draft` with a real draft: only with a stand-in for `gh`.
  - **The new test** `a_draft_is_published_only_if_it_is_whole_and_alone`, and the text of the draft in `a_second_run_leaves_one_complete_draft`, fail with the `scripts/release` of `main`.
  - **What a visitor sees**, looked up without a login on 2026-12-31: public, MIT, one branch, no tag, no release, one open issue. The files and the whole history of `main` were searched with patterns for home paths, e-mail
    addresses, IP addresses, names of the projects beside this one, and common forms of keys and tokens. No scanner for secrets is installed here. No secret and no real home path was found. Three things to know:
    1. `docs/decisions/2026-12-24-rename-to-qrun.md`, line 40, names a sibling project by its folder. It is in the history too. `the_loop` is a public project of the same owner (github.com/doomedramen/the-loop), so it is no private name.
    2. Every commit has the author's name and e-mail address, and `LICENSE` the name.
    3. The description on GitHub is still `Terse job queue for AI agents on top of pueue`, unlike the one in `Cargo.toml`, and issue 1, on the keychain, is still open.
  - **Checks** on e62453a (only this log came after it): `gtimeout 600 cargo test` on macOS, exit 0 in 2 min 6 s; `timeout 600 cargo test` on `qrun-linux`, exit 0 in 1 min 36 s. The first try on Linux ran no test: a `Cargo.toml` of the
    trial above lay in the folder over the clone. `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check`: clean.
  - Raised: `2026-12-31-a-warning-when-cargo-install-strips-on-macos.md`.
- 2026-12-31 (implementer, after the review): `try-release.yml` takes only a run of a push or by hand, from this repository, so never the scripts of a fork. The filter as it stands in the file gives the commit of the real run
  52801663143, and nothing for made-up runs of a fork, of a pull request, without a head repository, that failed, or of another workflow. `docs/releasing.md`: the tag is looked at before it is pushed, and a missing token
  has its own cure. The criterion on names is ticked, see 1. above. `cargo test --test docs --test release --test ci`: exit 0 in under 10 s; `actionlint` and `sh -n scripts/release`: clean.
- **The second half**, once this branch is on `main` and pushed:
  1. The push starts `Release` by itself, because `scripts/release` changed. If not: `gh workflow run release.yml`. Then `gh workflow run ci.yml`.
  2. `gh run list --limit 6` for the numbers. `scripts/ci look RUN` ends with 0 for both; with 3 it only waits for a Mac.
  3. `gh workflow run try-release.yml -f release=RUN`, with the number of the run of `Release`, then `scripts/ci look TRY`: five lines `passed`.
  4. `gh run view TRY --log | grep -A 20 'The mark of qrun'`: what macOS did with the quarantine mark. The lines say whether Gatekeeper is on at all on the runner (`spctl --status`); if it is off, the trial
     shows nothing, and that has to be said. Today the README says nothing of a download with a browser. If the marked `qrun` did not start, it needs a sentence, and so does `scripts/release-notes.md`.
  5. `gh run view TRY --log | grep -E 'is version|did not overlap|cargo install'`: each install, on both systems. `grep rust-objcopy` answers the ticket that was raised.
  6. A change outside `docs/`, `tickets/` and `STATUS.md` after that, also to the README, means steps 1 to 3 again on the new commit. That commit is the one to release.
- 2026-12-31 (merger): the first half, approved, is on `main`. The ticket stays in progress; the second half, above, begins once `Try a release` is on GitHub.
