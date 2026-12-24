# A repeated status check with nothing changed prints one "do not poll" line

| Field | Value |
|---|---|
| Date | 2026-12-24 |
| Made by | human |
| Ticket | 2026-12-24-status-repeat-check.md |
| Status | accepted; its line is changed by 2026-12-24-review-pack-recommendations.md, its rule for a terminal by 2026-12-24-gemini-cli-exceptions.md |

## Decision

The rule in [status](../features/status.md), "A repeated check": non-terminal output
only, same tasks and states as the previous call by anyone, within 5 minutes,
`--json` unaffected. Built in milestone 1.

## Why

The human: one of the biggest problems in use was agents constantly checking status
instead of waiting. Instructions alone did not stop it.

## Alternatives considered

- Queued notes that say the next step; `status --wait`; hiding `status` from the
  agent instructions: offered, not picked. Kept under "Ideas" in knowledge.
- No time window; applying the rule to `--json`; applying it at a terminal: not taken.

## Consequences

`status` keeps a small state file. An agent can still poll through `status --json`.
