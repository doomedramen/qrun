---
title: On macOS a stopped job can end before the rest of it has
status: done
milestone: 2. Hardened
priority: P1
area: queue
created: 2026-12-25
raised-by: agent
owner: loop-implementer
branch: 2026-12-25-macos-ends-a-stopped-job-early
rejections: 0
blocked-by:
---

## Problem

`cancel`, a daemon that stops, and the daemon after a crash stop a job (SIGSTOP), end what it has started, and end its
first process last (`src/tree.rs`). `docs/features/cancel.md` promises that nothing of the job is alive when the next
job of the group starts. The first process staying until then is what keeps the place in the group taken.

On macOS it does not always stay. When a process of the job's own group ends whose parent has ended before it, so that
launchd is its parent, the system takes the group for orphaned. It sends SIGHUP and SIGCONT to a group in which something
is stopped. The daemon runs in the session of launchd, which is why such a parent counts.

- The first process dies of the SIGHUP. If the daemon looks at its jobs just then (every 300 ms), it starts the next
  job, although other processes of this one may still be about to be ended, in most cases for a few milliseconds. That
  would be an overlap, which is on the "Must never happen" list. By reading, not seen.
- A first process that catches SIGHUP goes on until the kill. If it ends with a code of its own, `cancel` says
  `had already ended, failed (exit 3)`. Tried: it is so (the review of `2026-12-24-tests-for-the-commands`).

Seen, and repaired with `2026-12-24-tests-for-the-commands`: `cancel` said `had already ended, killed (exit 137)` of a
job that it had ended itself.

How to see it: stop every process of a job `sh -c '(sleep 60; true); true'` and kill the inner shell, then the `sleep`:
the first process is gone, 2 of 2 times. With the `sleep` first it stays, 2 of 2 times.
`a_job_that_the_system_ends_while_it_is_cancelled_is_cancelled` meets it every time.

## Acceptance criteria

- [x] On macOS the daemon does not start the next job of the group while anything of the cancelled one is alive, also
      for a job with a process that launchd has inherited. A test shows it with a part of the job in a process group of
      its own that is still there when the first process ends.
- [x] What `cancel` says of a job that catches SIGHUP and ends with a code of its own is decided and tested.
- [x] The same is looked at for a daemon that stops, and for the one after a crash.
- [x] A test covers the `!own_code` guard in `cancel()`: a copy of `a_job_that_the_system_ends_while_it_is_cancelled_is_cancelled`
  whose job starts with `trap 'exit 3' HUP`. Without the guard all tests on `cancel` pass, yet `cancel` says `cancelled task 0`
  of a job that `wait` reports as `failed (exit 3)`.

## Notes

- Within the job's own group all processes are killed at once, in no order. Ending each one before its parent helps where
  the parent is alive, and not where launchd has inherited the process before.
- What is outside the job's own group could be ended before anything in it.

## Log

- 2026-12-25: found by a test of `2026-12-24-tests-for-the-commands` that failed once in about 110 rounds.
- 2026-12-25: from the review of `2026-12-24-tests-for-the-commands`: a criterion on the `!own_code` guard added; the job that catches SIGHUP is tried, not only read.
- 2026-12-25 (implementer): done on the branch. Decision: `docs/decisions/2026-12-25-a-job-is-ended-from-the-outside-in.md`.
  - `src/tree.rs`: what is outside the job's own process group is ended before anything in it; a process before its parent; and on
    macOS a process that launchd has inherited together with the leader of its group, the leader first.
  - Found on the way, worse than the ticket says: a job that ignores or catches SIGHUP went on, and a cancelled one was reported as
    `ok (exit 0)`. The same with SIGTERM to the daemon, and in a group that the job had made. It needs no process of launchd's
    beforehand: a parent killed just before its child is enough. All repaired by the same order.
  - Also found: a process that went on after its SIGSTOP was not stopped again. `cancel` waited until its time was up, 3 seconds, while
    it ran. It is stopped again now.
  - Criterion 2: `had already ended, failed (exit 3)`, as `wait` says. macOS does not cause it any more, because the first
    process gets its SIGKILL first.
  - Criterion 3: a daemon that stops and the one after a crash use the same function. `a_job_does_not_go_on_while_it_is_ended`
    tests all three. After a crash, if a process outside the job's group cannot be ended, all of the job's own group now stays
    stopped; before, macOS could end the first process then, and the next command would not have found the other one.
  - Criterion 4: not a literal copy. The job of the old test gets no SIGHUP from macOS any more, so the tests send it
    themselves: `a_job_that_the_system_ends_while_it_is_cancelled_is_cancelled` (now on Linux too) and, with the trap,
    `a_job_that_ends_with_its_own_code_while_it_is_cancelled_keeps_it` (macOS; on Linux the first process is a shell of pueue's
    without the trap).
  - Left: with the daemon of an older qrun, on macOS, what `(CMD &)` has left in the job's own group can be a few milliseconds from its
    end when the next job starts. In `docs/features/cancel.md`.
- 2026-12-25 (implementer): evidence.
  - The new tests with the `src/tree.rs` from before, on the Mac: `what_has_left_the_group_of_a_job_is_ended_before_the_rest` fails 6 of 6,
    with 1 to 42 processes alive when the first one has ended; `a_job_does_not_go_on_while_it_is_ended` fails 3 of 3 in its first form
    (`had already ended, ok (exit 0)`). `a_job_that_goes_on_while_it_is_stopped_is_stopped_again` fails without its three lines, after 30 s.
    `what_is_outside_the_group_of_a_job_is_ended_first` fails without the order. Without `!own_code` the test with the trap fails.
  - An ordinary `cancel`, 16 each in queues of their own, beside other work: median 0.32 s before, 0.33 s after. A row of 100
    processes: 0.30 s before, about 0.55 s after, measured before a last change that asks the system less often.
  - First full run: Mac exit 0 (task 559); Linux exit 101 (task 560), three of the new tests, which counted the shells of the job. Repaired
    in the tests only.
  - Final state, rebased onto `main` at 90d3796: `scripts/q run -g heavy -- cargo test` on the Mac exit 0, 216 integration tests (task 565);
    the same in `qrun-linux` exit 0, 213 (task 566). `cargo build`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check`: clean.
- 2026-12-25 (merger): merged. `cancel`, a stopping daemon and the one after a crash end a job from the outside in, so that macOS
  does not let it go on. Review at 9ef17af: approve with changes, nothing blocking; follow-ups in
  `2026-12-25-group-with-a-process-of-another-user`. After the rebase onto `main`: `cargo build`,
  `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check` exit 0; `scripts/q run -g heavy -- cargo test` exit 0 (task 579).
