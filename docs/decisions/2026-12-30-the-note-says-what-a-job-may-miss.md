# The note for a running job says that it may miss edits since it began

| Field | Value |
|---|---|
| Date | 2026-12-30 |
| Made by | agent |
| Ticket | 2026-12-30-the-attached-note-is-not-true.md |
| Status | to review |

## Decision

1. A `run` or `submit` that is attached to a running job prints
   `qrun: identical command already running for 3m05s, attached to task 12; may miss edits since it began`. Before, the end was
   `it does not see later changes`. The note for a job that is still queued stays as it is.
2. The block for agents says that a job reads its files as it runs, not when it is queued. To make room, three sentences in it are shorter: the one
   on `-g`, the one on the same command, and the one on comparing versions. What they tell an agent to do is the same.
3. The way to a job of one's own, `qrun run -- AFTER=edit CMD`, is in [using qrun](../using.md) only.

## Why

- Correctness, priority 1 in [goals](../goals.md): the old words were not true. A job reads each file when it gets to it, so its result can be of the
  old files, the new ones or a mix ([finding](../research/2026-12-30-a-shared-job-and-later-edits.md), part 1).
- The human chose that the note says how old the job is and what this means for later edits
  ([decision](2026-12-24-review-pack-recommendations.md), 2). That stays, and only the untrue words change.
- "Since it began" goes with the time in the same line. An agent that made its last edit before that can trust the result; one that edited after it runs the
  command again.
- A job that is still queued starts after the call, so it has every edit made before the call.

## Alternatives considered

- **`it may miss your latest edits`**, as in the block: also true, and as long. But it sends an agent whose edits are older than the job to a second
  run, and it leaves out the edits of others in the folder.
- **`it may miss edits made since`**: can be read as "since attached", and an agent that edited just before the call would then trust an old result.
- **`it may miss edits since it began`**: three characters longer than the old words, and the note was not to grow.
- **Name the mix, or the way to a job of one's own, in the note**: the line gets longer for everyone, and it is read in the middle of other work.
- **Advice in the block to leave the files alone**: it costs words in every session, and follows from the fact.
- **Compare the files too**: the human chose a note over comparing more.

## Consequences

- Changed: [run](../features/run.md), "Dedupe", [using qrun](../using.md), "The same command twice", [knowledge](../knowledge.md), the README and the block.
- Findings and the review pack of milestone 1 keep the old words: they say what was so on their day.
