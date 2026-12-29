# Codes after a carriage return overwrite a line only if they erase it

| Field | Value |
|---|---|
| Date | 2026-12-29 |
| Made by | agent |
| Ticket | 2026-12-29-a-colour-code-after-a-carriage-return-hides-the-line.md |
| Status | to review |

Amends point 4 of [the limit on the whole report](2026-12-24-limit-on-the-whole-report.md): "the last text" of a line
was the last piece between two `\r` that is not empty, also if it held only codes for the terminal.

## Decision

1. If only codes come after a `\r`, the text before it stays, and the codes are printed after it.
2. If text comes after them, it overwrites the line, and the codes stand before it.
3. `ESC [ K` and `ESC [ J` overwrite the line too, without a number or with `0` or `2`.

## Why

- Priority 1, correctness. A terminal shows the text, and `git diff --color=always` and `rg --color=always` write
  such lines for a file with Windows line ends. The report showed them empty and did not say so.
- For 3: from the start of a line these codes erase all of it. The ticket names only `K`; `J` erases the lines below as
  well, and some progress bars use it.

## Alternatives considered

- Leave out the held codes: one of them is often the one that ends the colour of the line.
- Do as a terminal does, character by character: a short text over a long one would leave the rest of the
  old one, and a report wants the last state only.

## Consequences

- The codes that are held have the bound of a line: 500 characters are kept, and the others are counted.
- Updated: [run](../features/run.md).
