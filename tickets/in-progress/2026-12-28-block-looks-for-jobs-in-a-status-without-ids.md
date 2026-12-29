---
title: Send an agent that looks for jobs to cancel to a status that shows their ids
status: in-progress
milestone: 3. Released
priority: P2
area: cli
created: 2026-12-28
raised-by: agent
owner: loop-implementer
branch: 2026-12-28-block-looks-for-jobs-in-a-status-without-ids
rejections: 0
---

## Problem

The block for agents (`src/instructions.md`, the same text in the README under "For agents") says: "After stopping another agent, look at `qrun status` once
and cancel its jobs." If any caller has printed the table within the last 5 minutes and nothing has changed since, `status` answers
with one line that has counts and no ids. The agent then cannot find the jobs, and the line tells it not to ask again.

Steps, with the installed 0.2.0 and a `QRUN_HOME` of its own (output not at a terminal):

```
qrun submit -- sleep 60; qrun submit -- sleep 61
qrun status | cat      # the table
qrun status | cat      # a second caller:
qrun: 1 running, 1 queued, no change since 0.1s ago; do not poll, a wait returns when its task is done
```

`status` does what `docs/features/status.md`, "A repeated check", says, and that rule is the human's. The fault is in the block. `qrun status --json` always
shows every task with its id, directory and command.

## Acceptance criteria

- [ ] The sentence in the block leads to the ids whatever another caller did before. Proposed words, 7 bytes longer:
      "After stopping another agent, look at `qrun status --json` once and cancel its jobs."
- [ ] `src/instructions.md` and the README say the same (`the_readme_shows_the_instructions_that_qrun_prints` passes).
- [ ] When `status` prints its one line does not change.

## Notes

- [Finding](../../docs/research/2026-12-28-five-agents-with-only-the-block.md), trial 2.
- Against it: `--json` is also a way to poll. `tickets/done/2026-12/2026-12-24-first-status-shows-no-queue.md` had, as an option that was not picked, to name it in the
  line that `status` prints. Here only an agent that has just stopped another one reads it, with the word "once".
- `--json` has no mark `(nobody waits)`; the agent has to know the job by its directory and command.
- The release does not have to wait for this. It is better in it, because projects copy the block and keep the copy they have.
- `2026-12-26-readme-for-a-newcomer.md` changes the README at the same time.

## Log

- 2026-12-28: filed by the researcher.
