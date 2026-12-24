---
title: Do not let two jobs wait for each other's group
status: done
milestone: 2. Hardened
priority: P2
area: queue
created: 2026-12-24
raised-by: agent
owner: loop-implementer
branch: 2026-12-24-two-jobs-wait-for-each-other
rejections: 0
---

## Problem

`docs/features/run.md` ("Inside a job") refuses a `run` that waits for the job it is in, or for one
which that job was queued from. Two jobs that were queued separately can still wait for each other: one
in `heavy` calls `run -g gpu`, one in `gpu` calls `run -g heavy`. With a limit of 1 both groups stand
still until somebody cancels one of the two, and nothing says why.

Steps to see it, with a private `QRUN_HOME`:

```
qrun submit -g heavy -- sh -c 'sleep 1; qrun run -g gpu -- echo a'
qrun submit -g gpu -- sh -c 'sleep 1; qrun run -g heavy -- echo b'
```

After 8 seconds `qrun status` showed both jobs running and both inner tasks queued. `qrun cancel` of
the two jobs freed the queue.

From reading the code, not tried: the same happens when a job attaches, through dedupe, to a task that
was queued from elsewhere and that itself calls `run` in the group of the attaching job. `QRUN_HOLDERS`
of that task does not name the job that attached.

## Acceptance criteria

- [x] `docs/features/run.md` says what happens in both cases, by the decision procedure in
      `docs/decisions/README.md`.
- [x] The commands above behave as it says, and so does the case with the attached task.
- [x] Each behaviour has a test that fails on the commit before the change.

## Notes

- A job knows its holders from `QRUN_HOLDERS` (`src/holders.rs`; `docs/architecture.md`, "Inside a
  job"). Which job waits for which task is not recorded anywhere today.
- Options: refuse the second of the two waits; or only advise in the README against a `run` in another
  group from inside a job.

## Log

- 2026-12-24: filed while working on `2026-12-24-job-that-calls-qrun-hangs.md`.
- 2026-12-24: decided to refuse the wait that closes the circle, and nobody else
  (`docs/decisions/2026-12-24-refuse-the-wait-that-closes-a-circle.md`). New: `src/deadlock.rs`; `run` and
  `wait` in `src/cmd.rs` ask it under the lock and keep a locked file in the daemon's `waits/` while they
  wait inside a job. Docs: `run.md` ("Two jobs that wait for each other"), `submit-wait.md`,
  `architecture.md`.
- 2026-12-24: the commands above with a private `QRUN_HOME`: task 0 printed `qrun: task 1 waits for task 0,
  the job this command runs in, and neither would end; run this command without qrun` and ended with 125;
  task 1 then got `b` and exit 0, and the queue was empty. The task to attach to is covered in both orders
  by `a_job_and_the_task_it_attached_to_do_not_wait_for_each_other`.
- 2026-12-24: with the `src/` from before the change, `scripts/q run -g heavy -- cargo test --test
  integration --` with the four new tests: the two on circles fail, `a_wait_that_was_killed_refuses_nobody`
  and `a_run_that_gets_the_second_place_of_a_group_is_not_refused` pass, because nothing was refused then.
  Those two fail when `src/deadlock.rs` ignores the locks and the limits.
- 2026-12-24: rebased onto `main` (conflict in `wait` in `src/cmd.rs` with the change of `--tail`).
  `cargo build`, `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check` pass;
  `scripts/q run -g heavy -- cargo test` passes (exit 0, qrun task 117).
- 2026-12-24: known limit: a `run` left in the background by a job that does not need it counts as a wait
  of that job, as it already does for the job's own group, and can cause a refusal that was not needed.
- 2026-12-24 (merger): closed. Review verdict: approve with changes; the change is a follow-up, added as
  item 9 of `2026-12-24-small-cli-faults.md`. What changed: a `run` or `wait` that would close a circle of
  jobs waiting for each other's group is refused with exit 125. Rebased onto `main` without conflict;
  `cargo build`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check`, `cargo run -- status` and
  `scripts/q run -g heavy -- cargo test` all exit 0.
