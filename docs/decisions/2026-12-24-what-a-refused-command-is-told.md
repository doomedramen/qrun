# A refused command is told only what qrun knows, and never to run a queued command again

| Field | Value |
|---|---|
| Date | 2026-12-24 |
| Made by | agent |
| Ticket | 2026-12-24-what-run-refuses-and-prints.md |
| Status | to review |

Corrects "Nobody is refused by a guess" and "The refused command may run without qrun" in
[the refusal of the wait that closes a circle](2026-12-24-refuse-the-wait-that-closes-a-circle.md). What is
refused stays as decided there.

## Decision

1. **A job can be refused although nobody would have waited for ever.** qrun knows which `run` and `wait` go on
   in which job. It does not know whether the job needs them to end. A job that left a `run` in the background,
   or gave it a time limit, would have ended all the same. So the line says that the two jobs "could wait for
   each other for ever", and no longer that "neither would end".
2. **The line about a held group states the fact only**: which job holds a place in the group, and whether that
   is the job of the command or one it was queued from. It does not say that a job "would wait for itself".
3. **What the line advises** depends on what is known:
   - A command that is not in the queue: run it without qrun, if its own job holds the place or the job in the
     way waits for it. Otherwise that job may still be working, so the advice is `qrun submit`, which does not
     wait.
   - A `wait`, and a `run` whose command is already a task: its number, its state, and that `qrun wait ID`
     prints the result once this job has ended.

## Why

- Priority 1 in [goals](../goals.md), correctness: no overlap, and no job that runs twice. An agent does what
  the line says. "Run this command without qrun" cannot be done for a `wait`, and for a command that is queued
  already it makes a second run.
- To refuse too often is still better than to let a circle close: a refusal can be read, two groups that stand
  still cannot.

## Alternatives considered

- Find out whether the job needs the `run`: a shell does not tell, and a guess from the process tree would be
  wrong for scripts that call `wait` later.
- Say "would wait for itself" where the job holds the only place: also untrue for a command in the background.
- Allow the `run` where a place is free or the outer job waits for nobody: a change of the rule, not of the
  words. It is an idea in [knowledge](../knowledge.md).

## Consequences

- If the job in the way left its `run` in the background and works on, a command that is then run without qrun
  overlaps with it. qrun cannot see this.
- The check for a circle comes first now, so for an outer job that waits for this one the line is the one about
  two jobs that wait for each other. A refused `run` may have set the limit of its group from the config before.
- Updated: [run](../features/run.md), [submit and wait](../features/submit-wait.md), the README.
