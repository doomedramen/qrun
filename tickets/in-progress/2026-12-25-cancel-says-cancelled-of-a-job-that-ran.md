---
title: Do not say "cancelled" for a queued job that starts and ends just before its removal
status: in-progress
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

- [ ] `cancel` never prints `cancelled`, and never saves that result, for a queued task that has run.
- [ ] A `cancel` that dies at any point leaves no task that never starts.
- [ ] A test that fails on the commit before the change.
- [ ] `docs/features/cancel.md` still matches.

## Notes

- `started_though_refused` in `src/cmd.rs` has the same problem and stashes the task for 10 seconds, which pueue
  refuses for one that has started. The same would do here. To look at: a `cancel` that fails after that (the
  result cannot be saved, or pueue refuses the removal) leaves the task stashed for up to 10 seconds, and jobs
  behind it may overtake it; `a_cancel_that_the_daemon_refuses_leaves_no_result` checks that it is still `Queued`.
- [Decision](../../docs/decisions/2026-12-25-cancel-has-the-queue-saved-first.md).

## Log

- 2026-12-25: filed while working on 2026-12-24-cancel-while-queue-cannot-be-saved.md.
