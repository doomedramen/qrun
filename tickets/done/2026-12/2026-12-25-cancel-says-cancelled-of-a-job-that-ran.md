---
title: Do not say "cancelled" for a queued job that starts and ends just before its removal
status: done
milestone: 2. Hardened
priority: P2
area: queue
created: 2026-12-25
raised-by: agent
owner: loop-implementer
branch: 2026-12-25-cancel-says-cancelled-of-a-job-that-ran
rejections: 0
---

## Problem

`cancel` looks at a queued task, saves the result `cancelled` and asks the daemon to remove the task (`stop` in
`src/cmd.rs`). pueue removes finished tasks too. If the job starts and ends between the look and the removal,
`cancel` prints `cancelled`, exit 0, and the saved result says exit 130, though the job has run. Its real result
and its output are lost. pueue looks at its tasks every 300 ms, so this takes a pause of at least that between two
requests that follow each other: a very busy machine, or a command that was stopped for a moment.

Provoked with this test (the job of `first` ends when `go` is there):

```rust
let e = Env::new("ranfirst");
let first = e.submit("test", &e.until("go"));
e.wait_for_state(&first, "Running");
let id = e.submit("test", &format!("echo x >>'{}'; exit 5", e.home.join("ran").display()));
let (go, ran) = (e.home.join("go"), e.home.join("ran"));
e.before_request("Remove", move || {
    std::fs::write(go, "").unwrap();
    within_10s(|| ran.exists());
    std::thread::sleep(Duration::from_millis(800));
});
let o = e.qrun(&["cancel", &id]);
// exit 0, "qrun: cancelled task 1", the file `ran` has a line, and the saved result is `cancelled`.
```

## Acceptance criteria

- [x] `cancel` never prints `cancelled`, and never saves that result, for a queued task that has run.
- [x] A `cancel` that dies at any point leaves no task that never starts.
- [x] A test that fails on the commit before the change.
- [x] `docs/features/cancel.md` still matches.

## Notes

- `started_though_refused` in `src/cmd.rs` has the same problem and stashes the task for 10 seconds, which pueue
  refuses for one that has started. The same would do here. To look at: a `cancel` that fails after that (the
  result cannot be saved, or pueue refuses the removal) leaves the task stashed for up to 10 seconds, and jobs
  behind it may overtake it; `a_cancel_that_the_daemon_refuses_leaves_no_result` checks that it is still `Queued`.
- [Decision](../../docs/decisions/2026-12-25-cancel-has-the-queue-saved-first.md).

## Log

- 2026-12-25: filed while working on 2026-12-24-cancel-while-queue-cannot-be-saved.md.
- 2026-12-25 (implementer): `stop` in `src/cmd.rs` now holds a queued task for 10 seconds, looks at it again and then
  removes it, with the same code as `take_back` (`hold`, `still_held`). `cancelled` is said only if the hold was not
  over when the task was gone; otherwise `qrun: task ID may have run, or may run later ...`, exit 125, and no saved
  result. A refused `cancel` puts the task back at once (`Client::enqueue`).
  [Decision](../../docs/decisions/2026-12-25-cancel-holds-a-queued-job-first.md), `docs/features/cancel.md`.
  - Not solved, because pueue has no removal that depends on the state of a task: a `cancel` that is killed or stopped
    while it holds the task keeps it from starting for up to 10 seconds. It is then back in its place, but a job behind
    it may start first in that time. And a removal that reaches the daemon after the hold is over still deletes the
    result of a job that has run; `cancel` says then that it may have run.
  - The four new tests and the changed `a_task_that_starts_while_it_is_cancelled_is_killed`, with others about `cancel`
    and `take_back`, in one queued job (task 453): `cargo test --test integration -- cancel removal ...` passes 37 of
    37 with the change. With `src/` of the commit before it those 5 fail and 32 pass. The case of the ticket fails
    there with `qrun: cancelled task 1` and one line in `ran`.
  - Full suite on commit daa029d, both exit 0 with no failure: `scripts/q run -g heavy -- cargo test` on the Mac (task
    458: 86 unit, 171 integration, 4 of `scripts/q`), and `cargo test` in the machine `qrun-linux` (task 457: 84, 165, 4).
  - Rebased onto d961e41 and run again on e9d8edf, both exit 0 with no failure: the Mac (task 463: 87, 171, 4) and
    `qrun-linux` (task 462: 85, 167, 4). `cargo build`, `cargo clippy --all-targets -- -D warnings` and
    `cargo fmt --check` pass.
  - After that only `a_cancel_leaves_a_job_that_has_run_its_result` changed: when it failed (on the old code) it left its
    daemon running. `scripts/q run -g heavy -- cargo test --test integration a_cancel_leaves_a_job_that_has_run_its_result`:
    1 passed (task 469, on the Mac); clippy and fmt pass.
- 2026-12-25 (merger): landed. A queued task is held before `cancel` removes it, and `cancelled` is said only of a
  job that has not run. Review at e13e207: approve, no follow-up tickets. On 21f489e, rebased onto main:
  `cargo build`, `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check` exit 0;
  `scripts/q run -g heavy -- cargo test` exit 0 (task 489).
