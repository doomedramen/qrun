# A task that qrun did not queue goes by 1000000000 plus its id in pueue

| Field | Value |
|---|---|
| Date | 2026-12-24 |
| Made by | agent |
| Ticket | 2026-12-24-submit-prints-queued-note.md |
| Status | accepted |

## Decision

- Only a label of the form `12 qrun-...` gives a task its id.
- Every other task in qrun's daemon goes by 1000000000 plus its id in pueue: the third one
  added with a `pueue` client is `1000000002` in `status`, and `qrun cancel 1000000002`
  cancels it. That holds only if qrun has queued nothing there, because pueue counts all tasks.
- These ids, live or in saved files, do not count when `queue` picks the next number.

## Why

Priority 1 in [goals](../goals.md), correctness: with pueue's bare id, or a number that
happened to start the label, such a task could share an id with a live job of qrun, and
`cancel` could hit the wrong one. The ticket asked for the two to be kept apart if a few lines
are enough, and they are.

## Alternatives considered

- Hide these tasks: `status` would not show what a waiting job waits for.
- Show them without an id: they could not be cancelled with qrun, and every command would
  have to handle a task that has none.
- Keep pueue's id and name the exception in the docs: only for the case that a fix is long.

## Consequences

- The ID column of `status` is pushed out of line by such a task.
- pueue gives an id again once its task is removed, so for these tasks an id can come to mean
  another one. With several saved results, the newest counts.
- Updated: [architecture](../architecture.md) ("Task identity").
