# A report has at most 25,000 characters, unless the caller names a number of lines

| Field | Value |
|---|---|
| Date | 2026-12-24 |
| Made by | agent |
| Ticket | 2026-12-24-long-lines-unbounded-output.md |
| Status | accepted; the path of the log in the header, in point 3, is overturned by 2026-12-24-details-of-the-notes.md, point 5 (the header never names the log); point 4 is amended by 2026-12-29-codes-alone-overwrite-nothing.md |

Amends point 2 of [the details of milestone 2](2026-12-24-milestone-2-details.md), which limits only
the line. The 500 characters of a line stay.

## Decision

1. Without `--tail`, all that `run` or `wait` prints to stdout has at most 25,000 characters: the line
   about a saved result, the header, the output and the result line. The oldest lines are left out
   first, and the header counts the lines that are shown.
2. With `--tail N` there is no limit on the whole. N lines are printed, each cut at 500 characters.
3. When lines were left out, the header is `last N of K lines, full log PATH`, also if a line that is
   shown was cut. That line says so itself. (Replaced: the header no longer names the log, see
   [the details of the notes](2026-12-24-details-of-the-notes.md).)
4. "The last text" of a line overwritten with `\r` is the last one that is not empty, so a progress
   bar that ends each update with `\r` keeps its last update.
5. A log that cannot be read is one line on stderr. Before, the report said `no output`.

## Why

- Priority 2, small output. Claude Code shows about 30,000 characters. Of a longer output it shows only
  the first 2,000, and the result line comes last
  ([finding](../research/2026-12-24-waiting-in-each-harness.md), part 5). 60 lines of 500 characters come
  to about 31,500. 25,000 leaves room for the note on stderr, and it is the number the finding proposes.
- For 2: the caller asked for N lines, and N already bounds the size.
- For 5: priority 1, correctness. `no output` was not true.

## Alternatives considered

- The limit also with `--tail N`: nobody could then get more than about 50 long lines except with
  `log --print`, which prints everything.
- A shorter limit for a line: 400 characters would also fit, but it cuts compiler errors that 500 does not.
- Leave out the newest lines, or the middle: the end of the output is where a failure is reported.

## Consequences

[run](../features/run.md), "Output", states the limit. `--tail 60` can print more than no `--tail`.
