# The fix for reused job numbers belongs to milestone 1

| Field | Value |
|---|---|
| Date | 2026-12-24 |
| Made by | human |
| Ticket | 2026-12-24-id-names-another-job.md |
| Status | accepted |

## Decision

Asked "Should I move the fix for reused job numbers into milestone 1?", the human
answered: "Move it". It was filed for milestone 2.

The rule it brings: an id that `submit` or `run` has printed never comes to mean another
job for as long as the saved result of the first is kept.

## Why

Today a second `wait` can return another agent's exit code, and `cancel` can kill another
agent's job ([finding](../research/2026-12-24-one-id-two-jobs.md)). Both are on the "Must
never happen" list in [goals](../goals.md). Several projects with many agents are to share
one queue after milestone 1.

## Alternatives considered

- Leave it in milestone 2: not taken by the human.
- The "saved result" line alone: it is printed for saved results only, and in these cases
  the other job is still live.

## Consequences

- `ROADMAP.md`: milestone 1 has one more condition and one more thing to show.
- Milestone 1 is one ticket longer. How the numbers are made is left to the ticket.
