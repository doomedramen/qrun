---
title: Do not let a job that calls qrun wait for itself
status: in-progress
milestone: 2. Hardened
priority: P1
area: queue
created: 2026-12-24
raised-by: agent
owner: loop-implementer
branch: 2026-12-24-job-that-calls-qrun-hangs
rejections: 0
---

## Problem

A job holds a place in its group. When it calls `qrun run` (or `submit` and then `wait`) for
the same group, the inner task waits for that place and the job waits for the inner task.
With a limit of 1 this never ends, and every other job in the group stands still until
somebody cancels the outer one. Nothing says why. Steps to see it, with a private
`QRUN_HOME`: `qrun run -- sh -c 'qrun run -- echo inner'`.

It is easy to reach: the README tells agents to use qrun for heavy steps, and an agent that
queues a script or make target which already does so stops the queue for the whole machine.

## Acceptance criteria

The behaviour is decided: `docs/features/run.md`, "Inside a job".

- [ ] The command above ends by itself, and a job queued behind it runs. The inner `run` queues
      nothing, prints the one line of the doc and exits 125.
- [ ] The same through two levels: a job in `heavy` queues one in `gpu`, and that one runs a `run` in
      `heavy`.
- [ ] `wait`, inside a job, on a task that is queued in a held group, or on a task that holds one (its
      own id, for example), answers in the same way.
- [ ] Once the holding job has ended, a job that it left queued or running may use `run` in that group.
- [ ] A `run` in a group that is not held, any group of another `QRUN_HOME`, and `submit`, `status` and
      `log` inside a job work as before. The integration tests themselves run inside a job of the
      loop's queue.
- [ ] `docs/features/submit-wait.md` points to that section, and the README's block for agents says that
      a script which is queued must not call `qrun run` itself.
- [ ] Each behaviour has a test that fails on the commit before the change.

## Notes

- `docs/research/2026-12-24-use-it-as-an-agent.md`, part 1.
- qrun sets the environment of a job (`Client::add` in `src/pueue.rs`), so it can add a variable
  that names the daemon's directory and the id and group of each holding task. Ids are never given twice,
  so "has that task ended?" has a sure answer. It works with an older daemon too. `PUEUE_WORKER_ID` is no proof: a job
  in another pueue has it too.

## Log

- 2026-12-24: filed from the research turn on using qrun as an agent.
- 2026-12-24: plan of milestone 2: the answer decided (refuse, as long as the holder is unfinished).
