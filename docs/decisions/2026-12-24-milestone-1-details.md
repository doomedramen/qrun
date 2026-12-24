# Details of the milestone 1 behaviours are settled as the feature docs now state

| Field | Value |
|---|---|
| Date | 2026-12-24 |
| Made by | agent |
| Ticket | (spec gap audit) |
| Status | to review |

## Decision

A gap audit of milestone 1 listed points the docs left open. None needed the human.
Each was decided by the decision procedure and written into
[groups](../features/groups.md), [cancel](../features/cancel.md) ("Details"),
[log](../features/log.md) ("Which task") and
[submit and wait](../features/submit-wait.md).

## Why

- Priority 1, correctness: save before remove; never report "cancelled" for a running
  task; no fallback to an older task's log; fail before queueing if a limit cannot be
  set; reject a limit that does not fit.
- Priority 2, small output: nothing printed when a limit changes; no "saved result"
  line on a blocked wait.
- Implied by the docs: "the config wins" covers hand-set limits and attach; lowering a
  limit does not kill jobs, since killing would be new behaviour nobody chose.

## Alternatives considered

- Killing or refusing jobs when a limit is lowered below the running count: a new
  user-visible behaviour, so not an agent's to choose.
- Treating a task removed with raw pueue as cancelled (exit 130): qrun cannot tell
  it from a lost task, so it stays an error.

## Consequences

Tests for milestone 1 cover these cases. The overlap demo and the tests use private
groups, so the real `heavy` group's limit is not touched.
