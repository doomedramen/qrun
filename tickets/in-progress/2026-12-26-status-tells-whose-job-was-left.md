---
title: Let `status` tell whose a job is, and that its wait was stopped
status: in-progress
milestone: 3. Released
priority: P2
area: cli
created: 2026-12-26
raised-by: human
owner: loop-implementer
branch: 2026-12-26-status-tells-whose-job-was-left
rejections: 0
blocked-by: 2026-12-26-stopped-wait-says-the-job-goes-on.md
---

## Problem

Somebody who has just stopped an agent, or a person who looks at a full queue, wants to know which job was left and whose it is.
`status` answers neither. It cuts a long directory at its end, so that the same command from two worktrees gives two lines that differ
in the id only. And a job whose `run` or `wait` was stopped looks like any other. The human chose on 2026-12-26 to change both
(`docs/decisions/2026-12-26-answers-to-the-review-pack-of-milestone-2.md`).

## Acceptance criteria

- [ ] A directory that is too long for its column loses its start, not its end, and the cut is visible.
- [ ] A queued or running job is marked in the table if somebody waited for it with `run` or `wait`, each such wait was stopped
      (also by KILL), and nobody waits now.
- [ ] No mark for a job that was only submitted, for one that somebody still waits for, or for one that qrun cannot tell about, such as
      a job of an older qrun.
- [ ] A new `wait` takes the mark away.
- [ ] The mark is no change for "A repeated check": a repeated `status` still gets the "do not poll" line.
- [ ] What qrun writes down for this is gone when the job is collected or pruned, and refuses nobody: the check for jobs that
      wait for each other works as before.
- [ ] The README's block for agents does not get longer by this, and does not tell agents to look.
- [ ] `docs/features/status.md` (the table, and whether `--json` has the mark) and `docs/architecture.md` (the files) describe it, with
      a named test for each statement. The word for the mark is recorded in `docs/decisions/`.

## Notes

- `docs/research/2026-12-25-a-job-nobody-waits-for.md`, "Option 3 in detail": the files in `waits/`, written today only for waits
  inside a job, could tell the cases apart. Today whoever finds one without a lock deletes it.
- `docs/research/2026-12-26-a-day-with-only-the-readme.md`, part 6: the two worktrees.
- It waits for `2026-12-26-stopped-wait-says-the-job-goes-on.md` because both change how `run` and `wait` wait and end.
- `2026-12-26-status-watch-for-people.md` draws the same table.

## Log

- 2026-12-26: filed from the human's yes to the ideas in the review pack of milestone 2.
