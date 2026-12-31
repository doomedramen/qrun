# What stays the same in later versions is promised in public

| Field | Value |
|---|---|
| Date | 2026-12-31 |
| Made by | human |
| Ticket | 2026-12-29-what-stays-the-same-after-0-2-0.md |
| Status | accepted |

## Decision

The human's "Yes" in chat on 2026-12-31 to the seven recommendations of the [review pack of milestone 3](../../milestones/3-released/REPORT.md) (question 3): a short section in
[Using qrun](../using.md#what-stays-the-same), linked from the README. It names what scripts may rely on. If one of these has to change, the second number of the version goes up, and the notes of that release say
so first.

## Why

From 0.2.0 on, strangers build on qrun, and nothing told them what they can rely on. Other tools of this kind say it ([finding](../research/2026-12-29-what-binds-us-after-the-release.md), part 1).

## Alternatives considered

- **The same, but only in the architecture**: agents keep to it, but nobody outside knows.
- **Nothing**: whoever builds on qrun finds out.

## Consequences

- A ticket that changes something named in the section needs a new second number and a line in the release notes ([releasing](../releasing.md#a-later-version)).
- `tickets/open/2026-12-31-a-test-keeps-the-calls-of-the-0-2-0-block-working.md` is for the promise about older blocks.
- Updated: [using](../using.md), the README, [releasing](../releasing.md).
