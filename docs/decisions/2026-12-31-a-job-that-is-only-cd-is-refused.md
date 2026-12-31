# A job that is only `cd`, `export`, `set` or the like is refused, and qrun shows the right form

| Field | Value |
|---|---|
| Date | 2026-12-31 |
| Made by | human |
| Ticket | 2026-12-31-refuse-a-job-that-is-only-cd.md |
| Status | accepted |

## Decision

The human's "Yes" in chat on 2026-12-31 to the seven recommendations of the [review pack of milestone 3](../../milestones/3-released/REPORT.md) (question 7): yes, in the next version. The words are those of
the idea that was recommended: `cd`, `pushd`, `export`, `set`, `ulimit` and `umask`. The exact behaviour is in the ticket.

## Why

`qrun run -- cd web && ./bench.sh` queues only the `cd`, says `ok`, and the benchmark runs outside the queue, beside the jobs of others ([finding](../research/2026-12-30-a-first-job-in-an-ordinary-project.md), part 1).
A refusal also stops what stands behind the `&&`.

## Alternatives considered

- **Only the warning in the docs**, as today. It stays in any case, because qrun cannot see `cargo build && ./bench` at all.

## Consequences

- A call that ends with 0 in 0.2.0 then ends with 125, so the second number of the version goes up and the release notes say it first ([what stays the same](../using.md#what-stays-the-same)).
- Not built yet. Updated: [knowledge](../knowledge.md) ("In scope").
