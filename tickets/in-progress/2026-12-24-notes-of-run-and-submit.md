---
title: Tell an agent what is ahead, what it attached to and what it has not read
status: in-progress
milestone: 2. Hardened
priority: P2
area: cli
created: 2026-12-24
raised-by: human
owner: loop-implementer
branch: 2026-12-24-notes-of-run-and-submit
rejections: 0
blocked-by: 2026-12-24-long-lines-unbounded-output.md
---

## Problem

The human chose four changes to the short lines that `run`, `submit` and `wait` print
(`docs/decisions/2026-12-24-review-pack-recommendations.md`, 2, 4, 5 and 6). Today:

- An agent that fixes its code and repeats the command attaches to the job that already runs, and takes
  the result from before the fix for the new one.
- When a harness kills `run` and the job ends after that, nobody reads the result, and the same command
  runs the whole job again without a word.
- The note at queueing does not say how long the queue is, so an agent cannot choose between `run` and
  `submit`, or between waiting and coming back.
- When output is cut, the path of the log is printed twice, in the header and in the result line.

## Acceptance criteria

The behaviour is decided; the wording is in `docs/features/run.md`.

- [ ] The "queued" note says `, N ahead`, and says nothing about it when the job starts at once
      ("Behaviour", item 3). Shown with a limit of 1 and with a limit of 2.
- [ ] The "attached" note has its two forms, for a job that has started and for one that has not
      ("Dedupe").
- [ ] The line about a result that nobody has read is printed by `run` and `submit` when that section says
      so, and in none of the cases it excludes ("A result nobody has read"). `qrun wait ID` with the id it
      names prints that result.
- [ ] `submit` still prints only the id on stdout, after its notes.
- [ ] The header no longer names the log, neither when lines are left out nor when long lines are cut
      ("Output"). The result line does, as before.
- [ ] The README matches: the behaviour notes, the example of the output, and the block for agents, which says
      in a few words what `N ahead` and `does not see later changes` mean for the agent.
- [ ] Each of the four has a test that fails on the commit before the change.

## Notes

- `docs/decisions/2026-12-24-details-of-the-notes.md` (2 to 5) has the details and why.
- `queue`, `note_queued` and `report` in `src/cmd.rs`. `queue` already has all tasks of the daemon, finished
  ones included, and holds the lock.
- It waits for `2026-12-24-long-lines-unbounded-output.md`, which rewrites the header. That ticket still
  puts the path into the header; this one takes it out.
- "Under Gemini CLI" in the same doc is milestone 3, not part of this. It uses "ahead" too.

## Log

- 2026-12-24: filed from the human's answers to the review pack of milestone 1.
