# qrun does not refuse callers that are inside a sandbox

| Field | Value |
|---|---|
| Date | 2026-12-31 |
| Made by | human |
| Ticket | 2026-12-24-refuse-sandboxed-callers-or-not.md |
| Status | accepted |

## Decision

The human's "Yes" in chat on 2026-12-31 to the seven recommendations of the [review pack of milestone 3](../../milestones/3-released/REPORT.md) (question 1): it stays as it is. An agent
in a sandbox that can reach the daemon can give it a job, and the job runs with the user's full access. [Agents and sandboxes](../agents.md#what-the-sandbox-settings-open) says so.

## Why

The gap is in one setting of one harness (Codex with network access on), and Docker's daemon has the same one. Closing it puts new code where jobs can be lost. In the [priority order](2026-12-24-priority-order.md)
correctness comes first, and "a thin layer over pueue" third.

## Alternatives considered

From the [study](../research/2026-12-24-refusing-sandboxed-callers.md):

- **Refuse on the Mac only**: works, but by a function that Apple does not document, with about 150 lines and a comparison with pueue's code at every new version.
- **Refuse on the Mac and on Linux**: on Linux the way through systemd stays open, and callers in containers and some terminals would be refused by mistake.

## Consequences

- Nothing is built.
- Updated: [knowledge](../knowledge.md), [daemon](../features/daemon.md) ("Sandboxed agents").
