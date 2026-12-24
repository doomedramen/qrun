---
title: Do not let a job that calls qrun wait for itself
status: open
milestone: 2. Hardened
priority: P1
area: queue
created: 2026-12-24
raised-by: agent
owner: unassigned
branch:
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

- [ ] The command above ends by itself, and a job queued behind it runs. The inner command
      does not queue anything.
- [ ] The inner `run` prints one line that says that this job already holds a place in the
      group and that the command can be run without qrun, exit 125. (If you decide on another
      answer, such as running the inner command directly, record the decision.)
- [ ] The same holds for a `wait`, inside a job, on a task that is still queued in a group
      the job holds, and through two levels: a job in `heavy` queues one in `gpu`, and that one
      queues in `heavy`.
- [ ] A job may still use `run` for a group that neither it nor a job that waits for it
      holds, and any group of another `QRUN_HOME` (the integration tests do this under the
      loop's own queue). `submit` without a wait, `status` and `log` work inside a job as before.
- [ ] `docs/features/run.md`, `docs/features/submit-wait.md` and the README's block for agents
      say it.
- [ ] Each behaviour has a test that fails on the commit before the change.

## Notes

- `docs/research/2026-12-24-use-it-as-an-agent.md`, part 1.
- qrun sets the environment of a job (`Client::add` in `src/pueue.rs`), so it can add a variable
  that names the daemon's directory and the groups held. `PUEUE_WORKER_ID` is no proof: a job
  in another pueue has it too.

## Log

- 2026-12-24: filed from the research turn on using qrun as an agent.
