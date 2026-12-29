---
title: Find out why two processes of a cancelled job were still there, once on macOS
status: done
milestone: 3. Released
priority: P1
area: daemon
created: 2026-12-29
raised-by: agent
owner: loop-implementer
branch: 2026-12-29-two-processes-of-a-cancelled-job-were-left-on-macos
rejections: 0
---

## Problem

In a full suite on macOS, on a machine with a load of about 100 to 140, `the_leader_of_a_session_or_group_can_have_ended_before_the_job_is_ended` failed once for `cancel`:

```
thread '<unnamed>' panicked at tests/integration.rs:4698:17:
assertion `left == right` failed: cancel
  left: ["82038", "82044"]
 right: []
```

After `cancel`, and after `wait` had said `killed`, two processes were still in a process group of the job whose leader had ended. In that group each process starts the next one and
ends, within a millisecond. If they really went on, a job works on beside the next one, which must never happen (`docs/goals.md`). If they were only about to end, it is the test
that asks too early. Nobody knows which.

It was seen in 1 of 2 full suites (tasks 1429 and 1430). The test alone then passed 12 times out of 12, at a load of up to 196.

## Acceptance criteria

- [x] It is known whether such a process goes on after the job was reported as ended, for example by looking at its state and again a little later.
- [x] If it does: no process of the group is left when the result is given. If it does not: the test waits, with a limit, and still fails if one goes on.

## Notes

- `src/tree.rs`, `Running::end_rest` and `end` in `src/jobs.rs`; `docs/features/daemon.md`, "The processes of a job".
- `897704b` ("Let the next job wait for what is still ending at the last moment") is the newest change near it, and was in the tested version.

## Log

- 2026-12-29: filed from the suite of `2026-12-29-other-users-can-get-into-the-queue.md`, whose change does not touch this code.
- 2026-12-29 (implementer): **it goes on.** A program that cancels a job again and again, with a queue of its own, looks at the group right after `wait` and 50 ms later, and at the
  file that each process of the chain writes to. The chain was a small C program that leads its group, forks and ends, without a pause. Load 115 to 220, three trials side by side:
  | build | cancels | went on |
  |---|---|---|
  | `main` (444b51f) | 200 | 1 |
  | before the new list of processes (337c1e0^) | 200 | 2 |
  | this branch | 200, then 500 | 0 |

  Each time the numbers of the processes had changed after 50 ms (40666, then 40746) and the file had grown, with exit 137 from `wait`. With a pause of 0.5 or 1 ms in the chain, as in the
  test, `main` showed nothing in 740 cancels. At 1 or 2 in 200, 700 clean cancels fit the mend but do not prove it; the two tests below and the reasoning in the decision do more.
- Cause, two holes in `stop` (`src/tree.rs`), both only on macOS:
  1. macOS shows a process as stopped while its `fork` is still under way, and the child comes unstopped. A C program: 287 of 600 stops. If no thread runs or waits uninterruptibly: 0 of 2000.
     It has been there since `stop` was written (d309412, 2026-12-24).
  2. A process that is in the list but gone when it is looked at was left out without a word. New with 5c6e96c (2026-12-29). Shown only with a test that delays the looks.

  Which of the two left the processes 82038 and 82044 is not known. The build before 5c6e96c went on as well, so the first one alone is enough.
- Mend: [decision](../../docs/decisions/2026-12-29-a-process-on-macos-is-stopped-once-no-call-is-under-way.md), with the reason why no process of such a group gets through. It is in the one
  function that `cancel`, the end of the daemon, a crash and an ordinary end share. `end` in `src/jobs.rs` is not touched.
- Limit that stays: if the look never comes to rest within the 3 seconds, `stop` goes on with what it has found, as before, and what it has not seen is not named.
- Which versions: no tag exists, so nothing released has it. Every qrun built from `main` since 2026-12-24 has the first hole, the installed one too, until this is merged and installed.
- Cost: a job that leaves nothing is not looked at. The median of `cancel` in the trials was 1.13 s on `main` and 1.17 s here, side by side.
- Tests: `a_process_that_counts_as_stopped_starts_nothing_more` fails without point 1 (17 of 60), `a_chain_of_processes_is_ended_though_no_look_shows_one_of_them` without point 2 (6 of 6 runs);
  with the change the second passed 25 of 25.
- 2026-12-29 (implementer): rebased onto 82822cc; the only conflict was two functions side by side in `src/tree.rs`. The 700 cancels were made with the build before the rebase. After it, on macOS:
  `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check` clean, `scripts/q run -g qrun-mac -- gtimeout 600 cargo test`: exit 0 (task 1457). A run started before the rebase
  (task 1456) was cancelled after 43 s to rebase. On Linux, before the rebase only: clippy clean, `cargo test --lib tree::` 14 of 14.
  Raised: `2026-12-29-what-the-last-look-at-a-job-could-not-reach-is-not-named.md`.
- 2026-12-29, closed by the merger: on macOS a process counts as stopped only once no call of it is under way, and a process gone from the list is looked for again, so a chain of processes is ended. Review: approved. Landed in one stack with `2026-12-29-a-full-disk-hides-the-result-of-a-job.md`; the checks ran on the top of the stack, and their numbers are in that ticket's closing entry.
