---
title: Do not let a job that calls qrun wait for itself
status: done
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

- [x] The command above ends by itself, and a job queued behind it runs. The inner `run` queues
      nothing, prints the one line of the doc and exits 125.
- [x] The same through two levels: a job in `heavy` queues one in `gpu`, and that one runs a `run` in
      `heavy`.
- [x] `wait`, inside a job, on a task that is queued in a held group, or on a task that holds one (its
      own id, for example), answers in the same way.
- [x] Once the holding job has ended, a job that it left queued or running may use `run` in that group.
- [x] A `run` in a group that is not held, any group of another `QRUN_HOME`, and `submit`, `status` and
      `log` inside a job work as before. The integration tests themselves run inside a job of the
      loop's queue.
- [x] `docs/features/submit-wait.md` points to that section, and the README's block for agents says that
      a script which is queued must not call `qrun run` itself.
- [x] Each behaviour has a test that fails on the commit before the change.

## Notes

- `docs/research/2026-12-24-use-it-as-an-agent.md`, part 1.
- qrun sets the environment of a job (`Client::add` in `src/pueue.rs`), so it can add a variable
  that names the daemon's directory and the id and group of each holding task. Ids are never given twice,
  so "has that task ended?" has a sure answer. It works with an older daemon too. `PUEUE_WORKER_ID` is no proof: a job
  in another pueue has it too.

## Log

- 2026-12-24: filed from the research turn on using qrun as an agent.
- 2026-12-24: plan of milestone 2: the answer decided (refuse, as long as the holder is unfinished).
- 2026-12-24: implemented in `src/holders.rs`; `run` and `wait` check, `submit` only hands the list on.
  The variable `QRUN_HOLDERS` holds the label of each holding task, not its id and group: the label
  stays unique also when `last-id` is gone, and the daemon knows the rest. Docs: `run.md`,
  `submit-wait.md`, `architecture.md` ("Inside a job"), README.
- 2026-12-24: evidence. `scripts/q run -g heavy -- cargo test --test integration -- a_run_in_the_group
  a_wait_that_would a_job_that_has_ended inside_a_job_only`: 5 passed with the change, 5 failed with the
  `src/` of `main` ("task 0 does not end"). Submit, status, log, other groups and another `QRUN_HOME`
  already worked before, so their test fails there only by its first line, the refusal.
- 2026-12-24: two jobs that wait for each other's group are not covered by the doc and still hang:
  filed as `2026-12-24-two-jobs-wait-for-each-other.md`.
- 2026-12-24: rebased onto `main`. `cargo build`, `cargo clippy --all-targets -- -D warnings` and
  `cargo fmt --check` pass. `scripts/q run -g heavy -- cargo test` passes, also with `QRUN_HOLDERS` set
  to two jobs of another daemon, as the queue will set it once this is merged.
- 2026-12-24: closed. Review verdict: approve, no follow-ups. A `run` or `wait` inside a job that
  would wait for a group the job holds now exits 125 with one line. On the branch rebased onto
  `main`: `cargo build`, `scripts/q run -g heavy -- cargo test` (88 integration and 6 other tests
  passed, qrun task 68 exit 0), `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check`
  all passed.
