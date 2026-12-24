# A config syntax error names the line number and the parser's reason

| Field | Value |
|---|---|
| Date | 2026-12-24 |
| Made by | agent |
| Ticket | 2026-12-24-config-errors-one-line.md |
| Status | to review |

## Decision

A config file that is not valid TOML prints `qrun: bad config: line N: REASON`. `REASON`
is the TOML parser's message, with its line breaks replaced by `, `.

## Why

The docs ask for one line with the `qrun:` prefix but do not give the text for this case.
The parser's own output is several lines. The line number and the reason are what is
needed to fix the file, and they fit on one line (small output, `docs/goals.md`).

## Alternatives considered

- Only the first line of the parser's output: gives the location but not the reason.
- No location: the reader has to search the file.

## Consequences

`docs/features/groups.md` states the message.
