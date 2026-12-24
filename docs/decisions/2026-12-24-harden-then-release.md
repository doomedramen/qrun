# The next work on qrun is to harden what exists, then release it publicly

| Field | Value |
|---|---|
| Date | 2026-12-24 |
| Made by | human |
| Ticket | (spec interview) |
| Status | accepted |

## Decision

The loop first makes v0.1.0 solid (edge cases, a test per command, confirmed
behaviour), then packages qrun for other people.

## Why

The human's choice in the spec interview.

## Alternatives considered

- Harden only, staying a personal tool: not taken.
- New features first: not taken.
- Release as it is, without hardening: not taken.

## Consequences

Hardening comes before release work; new features wait. The human later cut the
hardening into two milestones ("Agreed behaviour", then "Hardened"); see `ROADMAP.md`.
