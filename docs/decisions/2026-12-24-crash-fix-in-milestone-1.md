# The fix for a daemon crash belongs to milestone 1

| Field | Value |
|---|---|
| Date | 2026-12-24 |
| Made by | human |
| Ticket | 2026-12-24-daemon-crash-overlap.md |
| Status | accepted |

## Decision

The human said: "move the daemon crash fix into milestone 1". It was planned for
milestone 2. What happens after an upgrade of qrun was in the same ticket; it stays in
milestone 2, as `2026-12-24-daemon-upgrade.md`.

Detail decided by an agent, for the human to review: the job that was running when the
daemon died is ended and reported as killed (exit 137). It is not left to finish
([daemon](../features/daemon.md), "After a crash").

## Why

Overlap past the limit is on the "Must never happen" list in [goals](../goals.md), and
correctness is the first priority there. For the detail: that a killed daemon takes its
job with it is already the rule when the daemon is stopped in the normal way.

## Alternatives considered

- Leave the fix in milestone 2: not taken by the human.
- Let the job finish and start the next one after it: once its daemon is gone nobody can
  learn its exit code, so qrun would have to guess a result, and every other job would
  wait for one that is of no use.

## Consequences

- `ROADMAP.md`: milestone 1 has one more condition and one more thing to show. Milestone
  2 keeps the same check on Linux.
- Milestone 1 is one ticket longer.
