# The block tells every agent that its build disturbs a benchmark, and to compare versions in turns

| Field | Value |
|---|---|
| Date | 2026-12-27 |
| Made by | human |
| Ticket | 2026-12-27-block-says-a-build-disturbs-a-benchmark.md |
| Status | accepted |

## Decision

Asked whether to add two pieces to the instructions for agents before the release, and told the price, the human answered: "sure".

- Builds: outside the queue, but inside it if anyone on this machine benchmarks.
- Comparisons: in one job and in turns, A B A B.

## Why

- One `cargo build --release` beside a queued benchmark made its median times 1.3 to 2.2 times as long. The block sent every build
  outside the queue and named the exception only under "Benchmarks", which the agent that compiles has no reason to apply to itself.
- The same program became 1.5 times as fast within one job of three minutes, so a version measured second can win for no reason.
- Measured on one Mac ([finding](../research/2026-12-27-a-build-beside-the-benchmark.md), parts 1 and 2).

## Alternatives considered

- Leave the block as it is and say it only in the README: a person reads that, and the agent that compiles does not.
- Queue every build: simple, but it makes the queue longer for everyone, also where nobody benchmarks.

## Consequences

- A queued build makes the others wait, and an agent often does not know whether anyone benchmarks. Whether agents follow the line was not tried.
- Words only: the program does nothing new. The block is built into it, so the change comes before the release.
