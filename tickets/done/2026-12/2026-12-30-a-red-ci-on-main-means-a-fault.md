---
title: Make a red CI on main mean a fault
status: done
milestone: 3. Released
priority: P2
area: release
created: 2026-12-30
raised-by: agent
owner: loop-implementer
branch: 2026-12-30-a-red-ci-on-main-means-a-fault
rejections: 0
---

## Problem

55 of 104 pushes to `main` have a red CI run. 29 of them are red only because GitHub had no Mac free (`The job was not acquired by Runner of type hosted even after multiple attempts`); 37 of 106 macOS jobs ended so
([finding](../../docs/research/2026-12-30-tune-up.md)). A red run is therefore no sign of a fault, and since 2026-12-29 12:38 no macOS job has finished. A release needs a green one.

40 of the pushes came less than 10 minutes after the one before, and 30 changed only docs and tickets. Each started every job.

## Acceptance criteria

- [x] A push to `main` ends the unfinished run of an older push, or the log says why not (`concurrency` in `ci.yml`). A version tag and a run by hand are never ended by a push.
- [x] It is looked up, with a source, what GitHub offers against "not acquired by Runner": another label for the Mac, a repeat by itself. What helps is done, at no cost in money and with the same checks on the same systems.
- [x] `docs/architecture.md` ("CI") says how to tell a missing machine from a failed check with one command, and what to do then. Today only the part on the release workflow does.
- [x] No check is removed or moved. `docs/checks.md` is still right.
- [ ] Two weeks later, or at the next tune-up: the share of red runs without a failed step, now 29 of 104.

## Notes

- Whether fewer runs get a Mac more often is not known: of the jobs less than 15 minutes after the last one 20 of 48 got none, of the others 17 of 57.
- Who looks at the CI after a push is point 5 of `2026-12-30-write-down-how-the-loop-queues-and-lands.md`.

## Log

- 2026-12-30: filed by the tune-up.
- 2026-12-30: raised to P2 by the orchestrator: the release builds its macOS programs on the same machines of GitHub, and the last macOS jobs were cancelled without one.
- 2026-12-30 (implementer): built. Decision, numbers and sources: `docs/decisions/2026-12-30-a-job-without-a-machine-is-started-again.md`.
  - **Cause**, from the jobs and annotations of all 115 runs since 2026-12-24 (`gh api .../runs/ID/jobs?filter=all`, `.../check-runs/ID/annotations`): each of the 43 cancelled
    macOS jobs has "not acquired by Runner", no step, and ended 15 minutes after it was created. None was ended by a push or a time limit. Machines: `macos-latest` 71 of 109,
    `macos-26` 3 of 8, `macos-15-intel` 6 of 6. GitHub confirms too few Macs with Apple silicon and plans more for January. No other free label is known to help.
  - **Changed**: `concurrency` in `ci.yml`; a run of `release.yml` by hand no longer waits in the group of the pushes, where a push could have ended it;
    new `repeat.yml` with `scripts/ci`, which starts jobs without a machine again; `docs/architecture.md` ("CI", "A red run", "The release workflow"); `docs/checks.md`.
    No check is removed or moved, and no label is changed. The triggers of `release.yml` stay: it ran on 5 of 107 pushes.
  - **The one command**, on real runs: `scripts/ci look` ends with 3 for 52790374439 (CI) and 52790374471 (Release), 1 for 52521227312 (a test failed on the Mac) and
    51629254739 (a failed test and a missing machine), 0 for 52787214165, and 4 for 52796657176 while it waited for a Mac; later 3, as it got none either.
  - **Draft**: in the 4 runs of Release whose Mac job got no machine, `Installer` and `Draft release` were skipped. Run 52350157522 got its Mac on the third try and then ran the installers.
  - **Checks**: `cargo test --test ci` 4 passed (1 s), `--test docs` 5 passed (3 s), `--test release` 2 passed (6 s), clippy (68 s) and `cargo fmt --check` without a finding. With each of
    four guards of `scripts/ci` taken out in turn, `--test ci` fails. No full suite, as the brief asked. The workflows were parsed as YAML only: `actionlint` is not installed.
  - **Open, can only be seen on GitHub after the push.** `scripts/ci repeat` was never run against GitHub, because it starts a run. Look at:
    1. `gh run list --workflow repeat.yml`: after the first run of CI without a Mac, a run of `Repeat` prints "Started again, try 2 of 8", and `gh run view ID` of the CI run shows a second attempt.
    2. If two pushes come soon after each other, the CI run of the first is `cancelled`, and that of the second goes on.
    3. The push of this branch changes `release.yml`, so it starts Release as well. It should start as before.
  - Raised: `tickets/needs-input/2026-12-30-what-if-github-has-no-mac.md` (Intel for the CI, docs-only pushes, the release without a Mac). One line added to the log of `2026-12-26-rehearse-the-release.md`.
  - The last criterion can only be met later, so it stays open.
- 2026-12-30 (implementer, after the review): the four changes of text are made. The branch is now two commits. The first has all but the workflow that starts runs again by itself.
  The second, "Start jobs without a machine again by itself", has `repeat.yml`, its test, its own decision record and its places in the docs. It can be left out as long as the human
  has not answered; the entry above describes both together. Without it, somebody runs `scripts/ci repeat ID`, and point 1 under "Open" falls away.
  I looked at SimoHypers/limusic, run 52607989458: tries 2 to 8 were started by `github-actions[bot]`, 15 minutes apart, and none got a Mac.
- 2026-12-30, merger: closed. Review approved. Landed: the commit without `repeat.yml`. A push ends the unfinished CI run of an older push, `scripts/ci` tells a missing machine from a failed check, and the docs say what to do.
  - **Open point for the next tune-up**: the last criterion (two weeks later, the share of red runs without a failed step, now 29 of 104) is not met yet and can only be met later.
  - **The automatic restart waits for the human** on the branch `repeat-runs-without-a-machine` (`repeat.yml`, which would act on GitHub by itself). Until then `scripts/ci repeat ID` is run by hand.
- 2026-12-30, merger: checks of the stack of this ticket and the two landed with it, on 4d97020. None had a failing test.
  - macOS: `cargo build` exit 0 (2.5 s), `cargo clippy --all-targets -- -D warnings` exit 0 (1.4 s), `cargo fmt --check` exit 0 (0.3 s).
  - macOS: `scripts/q run -g qrun-mac -- gtimeout 600 cargo test --no-fail-fast`: task 1818 ok, waited 0.2 s, ran 2m08s.
  - Linux (`qrun-linux`), task 1819 ok, waited 0.2 s, ran 2m06s: clippy exit 0 (14 s), `timeout 600 cargo test --no-fail-fast` exit 0 (111 s).
- 2026-12-30, merger: the human said yes to `repeat.yml`. The commit "Start jobs without a machine again by itself" from `repeat-runs-without-a-machine` landed on `main`, the workflow byte for byte as reviewed.
