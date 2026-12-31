# The loop runs its full suites in groups of its own, lands several branches with one suite, and repeats no suite that tells nothing new

| Field | Value |
|---|---|
| Date | 2026-12-31 |
| Made by | human |
| Ticket | 2026-12-30-write-down-how-the-loop-queues-and-lands.md |
| Status | accepted |

## Decision

The human's "Yes" in chat on 2026-12-31 to the seven recommendations of the [review pack of milestone 3](../../milestones/3-released/REPORT.md) (question 5):

1. Full suites run in the groups `qrun-mac` and `qrun-linux`, each with a limit of 1, and no longer in `heavy`.
2. Several approved branches land with one suite on each system. If a check fails, they land one by one.
3. A branch that changes only files in `docs/`, `tickets/`, `milestones/` and `.loop/`, or `STATUS.md` and `ROADMAP.md`, needs only `cargo test --test docs`, and with a change of
   `docs/using.md` also `cargo test --test integration`, which reads that page.
4. The reviewer does not repeat a full suite that passed on the same commit.
5. After a push the merger looks at the last finished CI run of `main`.

**Point 1 changes the [decision of 2026-12-24](2026-12-24-dogfood-the-queue.md)**, by which the loop's heavy jobs never overlap with those of the human's other projects. Now they can: a benchmark of another
project may run beside a suite of this one.

## Why

Measured over six days ([finding](../research/2026-12-30-tune-up.md)): in `heavy` a full suite on the Mac waited 39 minutes on average, in `qrun-mac` 1 minute. All suites together waited 99 hours
for 7.8 hours of running. 24 suites for branches with only docs all passed, and about 51 ran on code that had passed already.

## Alternatives considered

- **Back to `heavy`**: nothing overlaps, and fewer suites fail, but the long waits come back.
- **One branch, one suite**, **a full suite for docs**, **a second suite by the reviewer**: more chances to meet an unreliable test, for hours in the queue. The merger's suite stays.
- **Nobody looks at the CI**: as before. A fault that only GitHub's machines show is then found late.

## Consequences

- The price of point 1: beside other jobs the suite took 206 s in place of 87 s, and 16 of 37 failed in place of 13 of 64. The next tune-up measures again
  (`tickets/draft/2026-12-31-measure-the-loops-own-groups-again.md`).
- A branch of point 3 that changes anything in `docs/` also needs `cargo test --test unload`: that test reads all of `docs/` and guards against another logout of the human. (Detail added by an agent; the question did not name this test.)
- If another project measures times in `heavy`, point 1 has to be looked at again.
- Updated: `.loop/local.md`, `.loop/config.toml`, [architecture](../architecture.md#dogfooding), [checks](../checks.md).
