# A cut line takes back what an earlier line has set, and runs of NUL bytes are not printed

| Field | Value |
|---|---|
| Date | 2026-12-24 |
| Made by | agent |
| Ticket | 2026-12-24-what-run-refuses-and-prints.md |
| Status | to review |

Amends point 2 of [how a cut line looks](2026-12-24-how-a-cut-line-looks.md), which overlooks that a code left
out of a cut line can be the one that ends a colour. The rest of that decision stays.

## Decision

1. If a line longer than 500 characters had codes, and a printed line before it had some too, the line ends with
   `ESC ( B`, `\x0f` and `ESC [ 0 m`. They end colours, styles and another character set.
2. The characters U+0080 to U+009F, `\x0e` and `\x0f` are codes as well, and are left out of such a line.
   U+009B begins a code as `ESC [` does.
3. If two NUL bytes or more stand side by side in a log, the report has none of its NUL bytes, and one line
   after the header gives their number. On Linux it adds that output is lost if the job opened `/dev/stderr` or
   `/dev/stdout` with `>` or `tee`. The saved log keeps them.

## Why

- 1: without it, all that follows is red at a terminal, the result line included. An agent that reads a pipe gets
  no code that the job did not begin with one of its own.
- 3: hundreds of NUL bytes tell an agent nothing (priority 2 in [goals](../goals.md)), and it has to learn that
  output is missing (priority 1). Whether the job emptied its log or printed the bytes itself cannot be told, so
  the line says "if". The whole log is looked at, because the place can lie before the lines that are shown.
- A NUL byte that stands alone is a separator, as `find -print0` writes it, and is printed as before.

## Alternatives considered

- Print the resets of the cut line at its end: there can be thousands, and which code takes back which is a long
  list.
- One reset at the end of the output: the lines between would keep the colour.
- Open the log in append mode, so that there are no NUL bytes: see
  [the decision on such jobs](2026-12-24-a-job-can-empty-its-own-log-on-linux.md).

## Consequences

- A colour that the job wants to go on after a cut line with codes ends there.
- Not taken back: a hidden cursor and an open link. They do not change how text looks, and are rare in the output
  of a job.
- If the job prints nothing after it emptied its log, there are no NUL bytes, and the report cannot tell.
  Nor can it if the message that emptied the log is as long as what was lost, or longer.
- Updated: [run](../features/run.md), [log](../features/log.md).
