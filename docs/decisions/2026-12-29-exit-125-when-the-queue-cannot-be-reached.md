# qrun ends with 125, not 2, when the queue cannot be reached

| Field | Value |
|---|---|
| Date | 2026-12-29 |
| Made by | human |
| Ticket | 2026-12-29-exit-code-2-or-125-without-a-daemon.md |
| Status | accepted |

## Decision

If the daemon cannot be started or reached, or qrun cannot tell whose queue it is, the command ends with 125, as for every other fault of
qrun. It ended with 2 before. The line on stderr stays the same.

## Why

- 2 is also what `make` returns whenever a target fails. For `qrun run -- make test` the code did not tell "the tests failed" from "the tests never ran".
- One code now means "this is not the job's result". `docker run` and `timeout` use 125 in the same way, and jobs hardly use it.
- After the first release, scripts of other people may rely on the code. So it is changed before.

## Alternatives considered

- **Stay at 2.** It costs nothing, and the docs already said that a job can end with 2 as well and that the result line tells the two apart. But
  a script that goes by the code alone is misled in a common case.

## Consequences

- The code no longer tells whether it was the daemon. The line on stderr does.
- No code of qrun's own is 2. A 2 is the job's, or comes from a qrun from before the change.
- The block for agents says "After 125 read the message". The older one, "After 2 or 125 read the message", stays right.
- Older records and research name exit 2 for these cases. They keep their text; 125 holds now.
- Updated: [architecture](../architecture.md), [using](../using.md), [installing](../installing.md), [agents](../agents.md),
  [daemon](../features/daemon.md), [groups](../features/groups.md), [cancel](../features/cancel.md), [run](../features/run.md), [status](../features/status.md), [submit and wait](../features/submit-wait.md), [knowledge](../knowledge.md), the README and the block.
