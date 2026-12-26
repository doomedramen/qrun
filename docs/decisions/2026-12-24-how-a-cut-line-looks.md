# A line that is too long shows its first and last 250 characters, without colour codes

| Field | Value |
|---|---|
| Date | 2026-12-24 |
| Made by | agent |
| Ticket | 2026-12-24-cut-line-hides-its-end.md |
| Status | to review; point 2 is changed by 2026-12-24-what-a-report-leaves-out.md (such a line can end with three codes that take a colour back, and more characters count as codes), and so is point 3 for a log with NUL bytes side by side (they are left out); point 3 is also changed by 2026-12-24-an-overwritten-line-takes-back-colours.md (in a line that was overwritten with `\r`, codes that take a colour back can stand before the last text) |

Amends point 2 of [the details of milestone 2](2026-12-24-milestone-2-details.md), after which only the
start of a line was printed, and says what
[the limit on the whole report](2026-12-24-limit-on-the-whole-report.md) counts. Both numbers stay.

## Decision

1. A line of more than 500 characters is printed as its first 250, ` [N more characters] ` and its last
   250.
2. Such a line is printed without its codes for the terminal (colours and the like, `ESC [ ...` and
   `ESC ( ...`), and they are not counted in N. If 500 characters or fewer are left without them, all of
   the text is printed, and nothing counts as cut. The `ESC` of any other code is left out and the rest
   of it is printed.
3. A line of at most 500 characters, codes included, is printed as it is.
4. The 25,000 of the whole report are UTF-16 units.
5. If reading the log fails after lines were printed, the reason goes to stderr, no more lines are
   printed, and the result line follows.

## Why

- For 1: priority 1 is that the agent learns how its job went. An error can stand at either end of a line:
  a compiler starts with it, a progress line ends with it. Nothing says which is more common, so both get
  the same. 500 in all keeps the size of the output (priority 2).
- For 2: a colour that is opened and not taken back runs into the lines after it, and a code cut in two
  can swallow text. Without codes neither can happen, and the 500 characters are all text. A code that is
  not well-formed ends at once, so that it cannot hide an error.
- For 4: Claude Code shows about 30,000 "characters", and its
  [docs](https://code.claude.com/docs/en/tools-reference#output-limits) do not say what it counts. A text
  never has fewer UTF-16 units than characters (code points), so the limit holds for both.
- For 5: [run](../features/run.md), "Errors", already promises the result line for a log that cannot be read.

## Alternatives considered

- Print more of the end than of the start: the start names the file and the kind of an error.
- Keep the codes and add a reset after each part: it does not help with a code that is cut in two or with
  a link that is left open, and the codes use up the 500 characters.
- Find out what Claude Code counts by trying: it takes floods of output in a live session, and the answer
  may change with its next version.
- Count bytes: Chinese text would get a third of the room, and nothing suggests that a harness counts them.

## Consequences

[run](../features/run.md), "Output" and "Errors", says so. A cut line has no colour, also at a terminal.
A report of long lines of emoji shows about half as many lines as one of letters.
