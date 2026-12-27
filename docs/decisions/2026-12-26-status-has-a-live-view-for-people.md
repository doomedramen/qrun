# `status` gets a flag `--watch`, a live table for a person and not for agents

| Field | Value |
|---|---|
| Date | 2026-12-26 |
| Made by | human |
| Ticket | 2026-12-26-status-watch-for-people.md |
| Status | accepted |

## Decision

`qrun status --watch` shows the table of `status` and draws it again in place, about once a second
([status](../features/status.md), "Watching").

- It is a flag of `status`, not a command `watch`.
- It is for people only: without a terminal, under Gemini CLI and with `--json` it is a usage error that points to `qrun wait ID`.
- It is nothing more than the table: no keys, no scrolling, no cancelling.

## Why

- A person who wanted to see the queue move ran `status` in a loop with `clear`. That flickers, shows a change late, and each call
  counts as a check, so that an agent that asked meanwhile got the "no change" line and never the table.
- An agent could take a command `watch` for `wait`.
- Polling by agents is what qrun is there to end.

## Alternatives considered

- A command `watch`: see above.
- A view that can scroll or cancel: more than the table, and not asked for.

## Consequences

The README's block for agents does not name the flag.
