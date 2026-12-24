# A command gives the daemon 5 seconds for an answer, and collects a task under the lock

| Field | Value |
|---|---|
| Date | 2026-12-24 |
| Made by | agent |
| Ticket | 2026-12-24-typed-pueue-client.md |
| Status | to review |

## Decision

- An answer that takes longer than 5 seconds counts as a daemon that is not there. The
  command then does what it does for every silent daemon: it waits up to 10 seconds for an
  answer and ends with exit 2. A frozen daemon costs a command about 20 seconds.
- A finished task is collected (output copied, result saved, task removed) under the lock
  file, after a second look at the task. `log` copies the output of a live task under it too.
- A queued task gets a label that is unique to the `run` or `submit` that queued it. When
  the answer to the queueing is lost and the step is repeated, the command looks for its
  label first.

## Why

Priority 1 in [goals](../goals.md), correctness.

- pueue's blocking client has no time limit. The daemon needs milliseconds for an answer,
  so 5 seconds leaves room for a busy machine.
- Without the lock, the second of two waiters can find the output already removed and fail
  with exit 125, or, since pueue reuses ids, take another task's output or remove it
  ([audit](../research/2026-12-24-spec-research.md), edge case 2).
- Without the label, a task that was queued just before the daemon went away, and that ended
  before the repeat, would run twice.

## Alternatives considered

- A longer time limit: a frozen daemon then blocks each command for longer, and nothing is
  gained, because a request is repeated anyway.
- Taking a missing output file as "somebody else collected it": does not cover a reused id.

## Consequences

- A command that waits for the lock waits as long as the one that holds it. With a frozen
  daemon, commands started together therefore end one after the other.
- Updated: [daemon](../features/daemon.md), [architecture](../architecture.md).
