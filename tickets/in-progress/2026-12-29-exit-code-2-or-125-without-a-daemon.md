---
title: End with 125, not 2, when the queue cannot be reached
status: in-progress
milestone: 3. Released
priority: P2
area: cli
created: 2026-12-29
raised-by: agent
owner: loop-implementer
branch: 2026-12-29-exit-code-2-or-125-without-a-daemon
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

2026-12-29, by the human: option 1, 125.

## Acceptance criteria

- [ ] Every command that ended with 2 of its own ends with 125, with the same line on stderr as before. No code of qrun's own is 2 any more. A job that ends with 2 still gives 2.
- [ ] A test shows both: `run` without a queue that can be reached ends with 125, and a job's own 2 is passed on.
- [ ] `docs/architecture.md`, `docs/using.md`, the feature docs, the README and `src/instructions.md` say 125, and none still names 2 as a code of qrun. Records of the past (`docs/decisions/`, `docs/research/`, closed tickets) keep their text.
- [ ] A decision record, made by the human, with the option not taken.
- [ ] What an agent does with an older block ("After 2 or 125 read the message") stays right.
- [ ] Open tickets whose criteria ask for exit 2 say 125.

## Notes

- `docs/architecture.md`, "Exit codes"; `docs/using.md`, "Exit codes"; `docs/features/daemon.md`, "Errors"; `src/instructions.md` ("After 2 or 125").
- `docs/research/2026-12-29-what-binds-us-after-the-release.md`, part 2.

## Log

- 2026-12-29: filed by the research turn on CLI release practice.
- 2026-12-29: answered by the human, moved to `open/`. Best done when no other branch that adds an exit 2 is in flight.
