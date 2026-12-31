# The advice on the 15 ideas of the review pack of milestone 2 is taken, and the agent instructions come first

| Field | Value |
|---|---|
| Date | 2026-12-26 |
| Made by | human |
| Ticket | (review pack of milestone 2) |
| Status | accepted; question 2, which it left open, is answered by 2026-12-31-sandboxed-callers-are-not-refused.md: qrun refuses none |

## Decision

The human answered three of the four questions in the [review pack](../../milestones/2-hardened/REPORT.md), "Your answers", with
"yes":

- Question 1: milestone 2 is signed off, and with it the 32 decisions by agents that waited for review.
- Question 3: the text that agents get about qrun is corrected first in milestone 3
  (`2026-12-24-instructions-true-in-each-harness.md`).
- Question 4: the advice on the 15 ideas is taken.

Question 2, whether qrun refuses callers inside a sandbox, is not decided. It stays in `tickets/needs-input/`.

The ideas:

1. **Yes, in milestone 3**
   - A stopped `run` or `wait` says that its job goes on, and how to end it.
   - `log` says when it gives a copy of a job that has not ended.
   - Agents are told to put a time limit into a command that may hang (words only).
   - Three lines of advice for benchmarks (words only).
   - `status` shows the end of a long directory, and marks a job whose wait was stopped.
2. **Yes, after the release**
   - A result says how busy the machine was with other things.
   - A low priority for long jobs.
3. **Later**
   - Keep the computer awake while a job runs.
   - A result that could not be printed counts as unread.
4. **No**
   - A group that runs only while no other does.
   - Refuse a job's own group only when it would really wait for ever.
   - A `run` inside a job prints all its output.
   - Sign the release with an Apple Developer ID (no for now).
   - An unknown name in the config file is an error.
   - End a job some time after its wait was stopped.

## Why

The review pack gives the reason for each in a sentence. [Knowledge](../knowledge.md) has them in full, with the findings they
come from: 1 under "In scope", 2 under "After the release", 3 under "Ideas", 4 under "Rejected".

## Alternatives considered

The opposite answer to each, as the review pack put it.

## Consequences

- Tickets for 1: `2026-12-26-stopped-wait-says-the-job-goes-on.md`, `2026-12-26-log-says-that-a-job-has-not-ended.md`,
  `2026-12-26-status-tells-whose-job-was-left.md`. Both advices in words are criteria of
  `2026-12-24-instructions-true-in-each-harness.md`.
- 2 is no work of milestone 3 and has no tickets.
