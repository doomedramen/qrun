---
title: Decide whether a queue that cannot be reached keeps exit code 2, which make also uses
status: needs-input
milestone: 3. Released
priority: P2
area: cli
created: 2026-12-29
raised-by: agent
owner: unassigned
branch:
rejections: 0
---

## Problem

`qrun run` ends with the exit code of the job. If the queue itself cannot be reached, it ends with 2, and with 125 for every other fault of
qrun. But 2 is also what `make` returns whenever a target fails, so for `qrun run -- make test` a script cannot tell "the tests failed" from
"the tests never ran" by the code. Only the text shows it: without a result line, the job's code is not known. Programs of the same kind keep to codes that
jobs hardly use: `docker run` has 125 for a fault of its daemon, `timeout` has 125 for a fault of its own, and qex has 125 too.

The 2 has been there since the first version, and no decision gives a reason for it. After the release, scripts of other people may rely on it, so
this is the time to change it. The release does not have to wait: without an answer it stays 2.

## Question

Which code should it be when the queue cannot be reached?

1. **125, as for every other fault of qrun** (recommended). Then one code means "this is not the job's result". The price: about thirty places in the
   docs, one word in the block for agents, and the tests. A script can no longer tell by the code that it was the daemon; the line on stderr says so.
2. **Leave it at 2.** Costs nothing. The docs already say that a job can end with 2 as well and that the result line tells the two apart.

## Answer

## Notes

- `docs/architecture.md`, "Exit codes"; `docs/using.md`, "Exit codes"; `docs/features/daemon.md`, "Errors"; `src/instructions.md` ("After 2 or 125").
- `docs/research/2026-12-29-what-binds-us-after-the-release.md`, part 2.

## Log

- 2026-12-29: filed by the research turn on CLI release practice.
