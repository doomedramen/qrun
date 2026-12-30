---
title: Say what a running or waiting job sees of later edits
status: done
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

- [x] The note for a running job says no more than is true, and is not longer than now, for example `...; it may miss your latest edits`. The tests that compare it are changed with it.
- [x] `docs/features/run.md`, "Dedupe", says that the result can be of the old files, the new ones or a mix, and that a job which is still queued has all edits made before the call.
- [x] `docs/using.md` has 2 and 3 in a sentence or two each, with the advice to leave the files alone until the job has ended, or to queue from a worktree of one's own, and to give a script a name that nobody else uses.
- [x] The block (`src/instructions.md` and the README, which must stay the same) says 2, and gets no longer by it: something else there is shortened.
- [x] A decision records the new words, because the human chose the idea of the old ones (`docs/decisions/2026-12-24-review-pack-recommendations.md`, 2). That record gets the note that `.loop/local.md` asks for, and `docs/knowledge.md`,
      "Notes that tell an agent what it needs to know", is brought in line.

## Notes

- [Finding](../../docs/research/2026-12-30-a-shared-job-and-later-edits.md), parts 1 and 2 and "What B can do".
- Code: `note` in `src/cmd.rs`. Tests: `assert_attached_to_running` and one more place in `tests/integration.rs`.
- What qrun compares is not to change: the human chose a note over comparing more.
- `2026-12-30-the-readmes-comparison-hides-a-failure.md` changes the README too, in another section.

## Log

- 2026-12-30: filed by the research turn on races and identity.
- 2026-12-30, implementer:
  - The note now ends with `it may miss edits made since` (28 characters, before 29). Not the example of the ticket: "since" belongs to the time in the same line, so an agent whose last edit is older
    than the job need not run again. [Decision](../../docs/decisions/2026-12-30-the-note-says-what-a-job-may-miss.md); the record of the review pack has its note in the status.
  - The block: `A job reads its files as it runs, not when queued.` It has 3,450 bytes and 43 lines, before 3,452 and 43. Shortened for it: the sentences on `-g`, on the same command, and on comparing versions.
  - `docs/using.md`, `docs/features/run.md` ("Dedupe") and `docs/knowledge.md` are changed as asked.
  - Tried on macOS with the debug build and a `QRUN_HOME` of its own, `check.sh` = `cat a; sleep 2; cat b`, once each called from zsh, bash, sh and dash. Both files edited while the job **ran**: the first caller
    and the same command got `old`, `new`; `qrun run -- AFTER=edit sh check.sh` was queued as a job of its own and gave `new`, `new`. Edited while the job was **queued**: all three gave `new`, `new`. Exit 0 everywhere.
    A second call with `AFTER=edit` while that job ran was attached to it, one with `AFTER=edit2` was queued. So the docs say to take another value after the next edit.
  - The four tests that compare the note fail with the old `src/cmd.rs` (`0 passed; 4 failed`) and pass with the new one.
  - Checks: `cargo build` exit 0 (3 s); `cargo clippy --all-targets -- -D warnings` exit 0 (41 s); `cargo fmt --check` exit 0 (under 1 s); `cargo test --lib` 184 passed (13 s); `cargo test --test docs` 5 passed (3 s).
    Full suite once, `scripts/q run -g qrun-mac -- gtimeout 600 cargo test`: `task 1814 ok (exit 0), waited 0.2s, ran 3m08s`, no test failed. Only this log was written after it. No run on Linux: only words change.
- 2026-12-30, implementer, after the review:
  - `docs/using.md`: "To queue a test of your edits while the job with the old files still runs", because the new job waits behind the old one.
  - The note is not changed to `it may miss edits since it began`: that has 32 characters, more than the 29 of the old words, and the first criterion rules that out. `may miss edits since it began`, without the
    first "it", has 29 and cannot be read as "since attached". Offered to the coordinator.
  - `cargo build`, clippy and fmt exit 0 (1 s or less each); `cargo test --test docs` 5 passed (2 s); the four tests that compare the note and the two of `instructions` 6 passed (5 s).
- 2026-12-30, implementer: the coordinator said yes, so the note now ends with `may miss edits since it began` (29 characters, as many as the old words), in the code, the tests, the docs and the decision.
  Checks after it, all exit 0: `cargo build`, clippy, fmt, `cargo test --test docs`, and the tests that compare the note with those of `instructions`.
- 2026-12-30, merger: closed. Review approved. The note on an attached running job now says that it may miss edits since it began, and the docs say what a waiting job reads. The full suites of this stack on both systems ran on its top; numbers in the log of 2026-12-30-a-red-ci-on-main-means-a-fault.
