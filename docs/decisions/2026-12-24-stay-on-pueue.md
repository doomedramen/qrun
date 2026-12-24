# qrun stays on pueue; low CPU priority is fixed in how the daemon is launched

| Field | Value |
|---|---|
| Date | 2026-12-24 |
| Made by | agent, applying the human's rule |
| Ticket | 2026-12-24-daemon-reduced-priority.md |
| Status | to review; its second sentence is overturned by 2026-12-24-built-in-daemon.md |

## Decision

pueue is not replaced. qrun tells the user when the daemon runs at reduced macOS
priority, and documents and ships a setup in which it does not.

## Why

The human's rule, 2026-12-24: confirm whether this is an issue with pueue "that we
cannot get around, if it is we will need to replace" pueue with our own scheduler. It
is neither pueue's fault nor unavoidable
([finding](../research/2026-12-24-queued-job-priority.md)). Priority 3 in
[goals](../goals.md) (stay a thin layer over pueue) then decides.

The warning is implied by goal and priority 1: a benchmark that did not overlap but got
a tenth of the CPU is still a wrong result. "Self-setup of pueue" in
[knowledge](../knowledge.md) already asks for detecting a bad daemon state and giving
the exact fix.

## Alternatives considered

- Our own scheduler: a daemon of ours launched the same way has the same problem. A
  design without a daemon avoids it but loses `submit` and jobs that survive a killed
  `run`. Kept under "Ideas" in knowledge.
- Raising the priority of each job from inside: tried, macOS does not allow it.
- Documentation alone, with no warning: someone who already runs
  `brew services start pueue` would go on getting wrong results without knowing.

## Consequences

One more stderr line on macOS while the daemon is throttled, none otherwise. pueue is
in maintenance mode; if it is ever abandoned, this decision is opened again.
