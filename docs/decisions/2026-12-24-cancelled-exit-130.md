# A run or wait whose queued task is cancelled reports "cancelled" and exits 130

| Field | Value |
|---|---|
| Date | 2026-12-24 |
| Made by | human |
| Ticket | (spec interview) |
| Status | accepted |

## Decision

As written in [cancel](../features/cancel.md). In the same interview the human also
chose: the config file sets a group's limit on every use
([groups](../features/groups.md)); `wait` and `log` print one extra line naming the
task when they answer from a saved result ([log](../features/log.md)); `submit` prints
the "queued" note on stderr ([submit and wait](../features/submit-wait.md)).

## Why

The human's choices in the spec interview. 130 is what a shell gives for an
interrupted command, so agents already read it as "stopped, not failed".

## Alternatives considered

- Exit 124 (the code of `timeout`): means "timed out" elsewhere.
- Exit 125 with a result line: keeps a cancel looking like an qrun error.
- Saved result shown by creation time only, or inside every result line: not taken.
- Keeping today's behaviour for any of the four: not taken.

## Consequences

`cancel` on a queued task must save a result file. Exit 130 joins the published exit
codes. A job that itself exits 130 is told apart by the word in the result line.
