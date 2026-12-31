# A job can ask macOS for a permission in its own name, by a flag

| Field | Value |
|---|---|
| Date | 2026-12-31 |
| Made by | human |
| Ticket | 2026-12-26-a-flag-for-the-jobs-own-permission.md |
| Status | accepted |

## Decision

The human's "Yes" in chat on 2026-12-31 to the seven recommendations of the [review pack of milestone 3](../../milestones/3-released/REPORT.md) (question 2): only a job that is
queued with a flag asks in its own name. It is built after 0.2.0. The name of the flag is not fixed; the ticket has `--own-permissions` as an example.

## Why

Today macOS asks about `qrun`, and a yes then holds for every job of every agent ([finding](../research/2026-12-26-permission-for-the-jobs-own-program.md)). With a flag nothing that works today can break.

## Alternatives considered

- **Every job**: no flag to know, but jobs that read in Documents because `qrun` may would lose that, and a dialog that nobody answers very likely holds up its queue.
- **Leave it**: such a program has to run outside the queue, where it can overlap with jobs.

## Consequences

- Updated: [knowledge](../knowledge.md) ("After the release"), [daemon](../features/daemon.md), and the ticket, which has acceptance criteria now.
