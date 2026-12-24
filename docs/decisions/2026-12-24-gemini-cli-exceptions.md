# Under Gemini CLI, a wait shows a sign of life and a repeated status gets the one line

| Field | Value |
|---|---|
| Date | 2026-12-24 |
| Made by | human |
| Ticket | 2026-12-24-gemini-cli-wait-and-status.md |
| Status | accepted |

## Decision

The human answered "Both" to two special cases for Gemini CLI, which sets `GEMINI_CLI=1` for each
command. No other agent notices either.

- **A.** While it waits, qrun prints one short line every 4 minutes
  ([run](../features/run.md), "Under Gemini CLI").
- **B.** A repeated `status` gives the "do not poll" line there, although the output is a terminal
  ([status](../features/status.md), "A repeated check").

Both are built in milestone 3.

## Why

Gemini CLI cancels a command that is silent for 5 minutes, and runs commands in a pseudo-terminal, so that
qrun takes it for a person ([finding](../research/2026-12-24-waiting-in-each-harness.md), parts 3 and 4).

## Alternatives considered

- The line every 4 minutes for everybody: costs every other agent about 15 lines an hour.
- No colour there either: part of the idea, but not of the question that the human answered. Colour stays
  as it is.

## Consequences

- B changes one condition of [the decision on the repeated check](2026-12-24-status-repeat-check.md), "a
  person at a terminal always gets the table", for a shell that Gemini CLI started.
- Both rest on Gemini's docs and source. Neither has been tried in Gemini CLI itself.
