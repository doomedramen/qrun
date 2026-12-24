# `cancel` names the jobs that the cancelled one waited for, and does not end them

| Field | Value |
|---|---|
| Date | 2026-12-24 |
| Made by | agent |
| Ticket | 2026-12-24-cancel-leaves-what-the-job-queued.md |
| Status | to review |

## Decision

After `qrun: cancelled task ID`, `cancel` prints one line on stdout for each unfinished job that the
cancelled one was waiting for with `run` or `wait`. It gives the id, the state, the command that cancels it,
and what it runs ([cancel](../features/cancel.md), "Jobs that the cancelled one waited for"). It ends none of
them.

## Why

- Priority 1 in [goals](../goals.md), correctness: "no lost job". Another agent may have attached to the
  inner job, and qrun cannot see a `run` or `wait` outside a job. Ending it would be a guess.
- Priority 2, small output: a line is printed only for a job that is left. It holds the command, cut to 60
  characters as in `status`, because an agent that cancelled a script does not know the id of what the
  script queued.
- Priority 3, simplicity: the files in `waits/` already say who waits for what
  ([architecture](../architecture.md), "Inside a job").
- stdout, because the line belongs to the answer: without it "cancelled" is easily read as "nothing of it
  runs any more".

## Alternatives considered

- End the inner job too. It can take a job from somebody who waits for it.
- End it only if no other wait is known. The waits that are known are not all of them.
- An option of `cancel` that ends all of them. The printed command does the same, one job at a time.
- Name also what the inner job waits for. Whether that is to end too is a question only once the inner job is
  cancelled, and that `cancel` names it.
- Name the jobs handed over with `submit`. They are meant to go on, and nothing records them.

## Consequences

- To end a chain of jobs takes one `cancel` for each.
- A `cancel` of an older qrun names nothing, and a wait that is not written down is not known.
  [cancel](../features/cancel.md) lists these cases.
