---
title: Decide what status tells an agent that has not seen the queue yet
status: needs-input
milestone: 2. Hardened
priority: P2
area: cli
created: 2026-12-24
raised-by: agent
owner: unassigned
branch:
rejections: 0
---

## Problem

`status` answers with the one "no change, do not poll" line when nothing has changed since the last
call by any caller. On a machine shared by several agents, the last caller is often another agent. So
an agent that calls `status` for the first time can be told not to poll, and does not learn whether
anything is queued or running. Seen on `main` at `1abbd35`: agent A got the table; agent B, one second
later and for the first time, got only
`qrun: no change since 1.0s ago; do not poll, a wait returns when its task is done`.

"By any caller" is part of a decision you made
(`docs/decisions/2026-12-24-status-repeat-check.md`), so an agent does not change it.

## Question

Should the one line also say what is in the queue?

1. **Add the counts to the line** (recommended):
   `qrun: 1 running, 2 queued, no change since 20s ago; do not poll, a wait returns when its task is done`.
   Still one line, still by any caller, and a newcomer learns how busy the queue is.
2. Name the way out in the line: `... (qrun status --json shows the queue)`. This also shows a polling
   agent how to go on polling.
3. Compare only with calls of the same agent. qrun has no sure way to know who calls, and guessing (for
   example by parent process) can bring the polling back.
4. Leave it as it is.

It would touch `docs/features/status.md`, the README (behaviour notes and the block for agents),
`src/cmd.rs`, its tests, and the decision named above.

## Notes

`docs/research/2026-12-24-use-it-as-an-agent.md`, part 4.

## Log

- 2026-12-24: filed from the research turn on using qrun as an agent.
