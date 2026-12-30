# A job that got no machine from GitHub is started again, on the same system

| Field | Value |
|---|---|
| Date | 2026-12-30 |
| Made by | agent |
| Ticket | 2026-12-30-a-red-ci-on-main-means-a-fault.md |
| Status | to review |

## Decision

1. A push to `main` ends the unfinished CI run of the push before it. Runs by hand, for pull requests and for tags, and runs that were started again, are ended by no push.
2. `scripts/ci look ID` tells a missing machine from a failed check. `scripts/ci repeat ID` starts the jobs again that got no machine, up to eight tries in all, and only
   if no check failed and the workflow has no newer run of the same kind (push, pull request or by hand) for the same branch or tag.
3. The labels of the machines stay: `macos-latest`, `macos-26`, `macos-15-intel`.

## Why

**What happens.** All 43 cancelled macOS jobs of 2026-12-24 to 2026-12-30 have the message `The job was not acquired by Runner of type hosted even after multiple attempts`,
no step, and an end 15 minutes after they were created. None was ended by a push or by `timeout-minutes`. The jobs that got a machine got it after 0, 5 or 10 minutes.

| Label | Processor | Got a machine |
|---|---|---|
| `macos-latest` (`ci.yml`) | Apple silicon | 71 of 109 |
| `macos-26` (`release.yml`) | Apple silicon | 3 of 8 |
| `macos-15-intel` (`release.yml`) | Intel | 6 of 6 |
| the three Linux labels | | all |

On Apple silicon 13 of 39 got one between 16:00 and 20:00 UTC, and 61 of 78 at other hours. Of the 23 jobs that came up to 30 minutes after one without a machine, 10 got one.

**What GitHub says** (read 2026-12-30):

- "This is a capacity issue with the macOS hosted runners", seen on arm64 `macos-15` and `macos-26`, now and then on `macos-15-intel`. The end after 15 minutes
  is automatic. To start again "doesn't reliably help", it can take several attempts
  ([actions/runner-images#15291](https://github.com/actions/runner-images/issues/15291#issuecomment-7035028373), 2026-11-20).
- More Macs are planned for January, and public repositories should be roughly back to normal over January and February. The larger, paid machines have room now
  ([an employee of GitHub](https://github.com/community/community/discussions/211885#discussioncomment-20363545), 2026-12-13).
- `macos-latest`, `macos-15`, `macos-26` and `xcode-27` are all Apple silicon ([runners](https://docs.github.com/en/actions/reference/runners/github-hosted-runners)). An account may use five Macs at
  a time ([limits](https://docs.github.com/en/actions/reference/limits)). No setting for the 15 minutes was found.

**So**: no free label for Apple silicon is known to be better, and what is left is to try again. If each repeat gets a machine 10 of 23 times and none depends on the one before, all seven fail about once in 50 times. In truth they depend on each other, so it is more often: another project missed eight times in a row
([run 52607989458](https://github.com/SimoHypers/limusic/actions/runs/52607989458), 2026-12-29).
Rule L11 forbids to repeat a failing check until it passes. A job without a machine has checked nothing, and a run with a failed check is left alone.

## Alternatives considered

- **The Intel label for the CI**: it got a machine each time, but it is another system. Rule L17 leaves that to the human: `tickets/needs-input/2026-12-30-what-if-github-has-no-mac.md`.
- **Larger machines**: cost money. **A machine of our own**: the repository is public, so a pull request could run its code there.
- **`continue-on-error` for the Mac**: hides real failures.
- **To end older runs of `release.yml` too**: five runs in six days, and it starts on `main` only for three files. It takes few Macs from the CI, and it is the rehearsal
  of the release, so its triggers stay.

## Consequences

- If pushes follow each other quickly, only the newest gets a full result. 41 of 109 macOS jobs would have been ended so.
- `docs/architecture.md` ("A red run", "The release workflow") and `docs/checks.md` are updated.
