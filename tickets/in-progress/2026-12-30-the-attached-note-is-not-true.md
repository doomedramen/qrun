---
title: Say what a running or waiting job sees of later edits
status: in-progress
milestone: 3. Released
priority: P2
area: cli
created: 2026-12-30
raised-by: agent
owner: loop-implementer
branch: 2026-12-30-the-attached-note-is-not-true
rejections: 0
---

## Problem

1. **The note says something that is not true.** A `run` or `submit` that is attached to a running job prints `...; it does not see later changes`, and
   `docs/features/run.md`, "Dedupe", says that "the result will be that of the code before the edit". But a job reads each file when it gets to it. Of a script with several steps, the later steps
   see the edit, and the result is of a mix. `docs/using.md`, "The same command twice", shows the same note. The block for agents has it right: "may miss your latest edits".

   ```
   echo old >a; echo old >b; printf 'cat a\nsleep 3\ncat b\n' >check.sh
   qrun run -- sh check.sh & sleep 1; echo new >a; echo new >b
   qrun run -- sh check.sh       # the note, then: old, new
   ```

   An agent takes a failure that its own unfinished edit caused for one of the old code.
2. **No page for users says that a waiting job reads its files when it starts**, not when it is queued. An agent that queues a run of the old version and goes on editing gets the new one tested. Two agents in
   one folder that both write `job.sh`: the first one gets the result of the second one's script, `ok (exit 0)`, without a sign.
3. **No page says how to get a job of one's own for the new code** while the old one runs, without a `cancel` that takes the result from somebody else. It works today with a variable that changes the
   command: `qrun run -- AFTER=edit sh check.sh`.

## Acceptance criteria

- [ ] The note for a running job says no more than is true, and is not longer than now, for example `...; it may miss your latest edits`. The tests that compare it are changed with it.
- [ ] `docs/features/run.md`, "Dedupe", says that the result can be of the old files, the new ones or a mix, and that a job which is still queued has all edits made before the call.
- [ ] `docs/using.md` has 2 and 3 in a sentence or two each, with the advice to leave the files alone until the job has ended, or to queue from a worktree of one's own, and to give a script a name that nobody else uses.
- [ ] The block (`src/instructions.md` and the README, which must stay the same) says 2, and gets no longer by it: something else there is shortened.
- [ ] A decision records the new words, because the human chose the idea of the old ones (`docs/decisions/2026-12-24-review-pack-recommendations.md`, 2). That record gets the note that `.loop/local.md` asks for, and `docs/knowledge.md`,
      "Notes that tell an agent what it needs to know", is brought in line.

## Notes

- [Finding](../../docs/research/2026-12-30-a-shared-job-and-later-edits.md), parts 1 and 2 and "What B can do".
- Code: `note` in `src/cmd.rs`. Tests: `assert_attached_to_running` and one more place in `tests/integration.rs`.
- What qrun compares is not to change: the human chose a note over comparing more.
- `2026-12-30-the-readmes-comparison-hides-a-failure.md` changes the README too, in another section.

## Log

- 2026-12-30: filed by the research turn on races and identity.
