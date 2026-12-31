# Security holes are reported in private, through GitHub

| Field | Value |
|---|---|
| Date | 2026-12-31 |
| Made by | human |
| Ticket | 2026-12-29-a-private-way-to-report-a-security-hole.md |
| Status | accepted |

## Decision

The human's "Yes" in chat on 2026-12-31 to the seven recommendations of the [review pack of milestone 3](../../milestones/3-released/REPORT.md) (question 6): GitHub's private
vulnerability reporting. The human switches it on (repository Settings, "Advanced Security", "Private vulnerability reporting"). [`SECURITY.md`](../../SECURITY.md) says how to use it, and that
`qrun run` runs any command with the user's rights on purpose.

## Why

The README sent every report to public issues, so whoever found a hole could only publish it.

## Alternatives considered

- **An e-mail address in `SECURITY.md`**: publishes an address of the human.
- **Nothing for now**: reports stay public.

## Consequences

- Until it is switched on, GitHub shows no "Report a vulnerability". `SECURITY.md` says what to do then, so it is true before and after.
- Updated: `SECURITY.md` (new), the README.
