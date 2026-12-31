# The checks stay as they are while GitHub has too few Macs

| Field | Value |
|---|---|
| Date | 2026-12-31 |
| Made by | human |
| Ticket | 2026-12-30-what-if-github-has-no-mac.md |
| Status | accepted |

## Decision

The human's "Yes" in chat on 2026-12-31 to the seven recommendations of the [review pack of milestone 3](../../milestones/3-released/REPORT.md) (question 4), 1a, 2a and 3a:

1. The macOS job of the CI stays on Apple silicon and is repeated when it got no machine. This was recommended until the end of February 2027.
2. A push that changes only docs and tickets starts every job, as any other.
3. If a release has no Mac after eight tries, it waits and is started again later. The tag stays.

## Why

The suite runs on Apple silicon before each merge anyway, and nothing of a release is public before its draft is. GitHub expects to have enough Macs again over January and February
([numbers and sources](2026-12-30-a-job-without-a-machine-is-started-again.md)).

## Alternatives considered

- **The CI on `macos-15-intel`**, alone or beside Apple silicon: it always got a machine, but the suite has never run on Intel, and alone it would lose the only clean Mac with Apple silicon.
- **Only the docs test for docs**: loses a full run on commits that change no code. A push to `main` ends the run before it, which saves much of this already.
- **A larger machine of GitHub for the release**: needs an organization with a paid plan.
- **Build the Apple silicon binary on Intel**: it could not be tried there.

## Consequences

- A push or a release sometimes waits hours for its Mac.
- No workflow changes. [Checks](../checks.md), [releasing](../releasing.md) and [architecture](../architecture.md#a-red-run) said so already.
