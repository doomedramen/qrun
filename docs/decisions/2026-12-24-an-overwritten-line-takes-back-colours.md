# An overwritten line takes back what an earlier line has set, before its last text

| Field | Value |
|---|---|
| Date | 2026-12-24 |
| Made by | agent |
| Ticket | 2026-12-24-overwritten-line-loses-its-reset.md |
| Status | to review |

Extends point 1 of [what a report leaves out](2026-12-24-what-a-report-leaves-out.md) from cut lines to lines that
were overwritten with `\r`.

## Decision

If the overwritten text of a line had codes for the terminal, and a printed line before it had some too, `ESC ( B`,
`\x0f` and `ESC [ 0 m` are printed before the last text of the line.

## Why

- The reason is the one for a cut line: a code that is not printed can be the one that ends a colour, and then all
  that follows keeps it at a terminal, the result line included.
- They stand before the last text and not after it, because the lost codes came before it. Its own codes are
  printed, so a colour that it begins goes on as the job wrote it.

## Alternatives considered

- At the end of the line, as in a cut line: a colour that the last text begins for the lines after it would end.
- Print the lost codes themselves: a progress bar can have thousands.

## Consequences

- A colour that began in an earlier line and that the job wants to go on ends at such a line, also if the lost
  codes did not end it.
- Output without codes is printed as before.
- Updated: [run](../features/run.md).
