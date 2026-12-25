# Of 17 changes to pueue, two go unnoticed by the tests and one is noticed only by luck

Date 2026-12-25. Track: the pueue boundary. The question: qrun relies on how the built-in pueue behaves inside, not
only on its messages. Which of these reliances would break without a word when the pin is moved, and does a test
fail for each?

## Answer

No defect of qrun with the pinned pueue 4.0.5 was found. Of 17 changes to pueue, 14 make a test fail or hang that is about
that behaviour. Two went unnoticed by the 23 tests that were run, and for one the test meant for it passes:

| | What is not held | What a user would get | Goes to |
|---|---|---|---|
| 1 | `cancel` ends a job with SIGKILL | overlap: what ignores SIGTERM goes on beside the next job | criterion in `2026-12-24-tests-for-the-commands.md` |
| 2 | A new task gets an id above those of all live ones, so jobs start in the order in which they were queued | a later job overtakes earlier ones; no doc promises the order | the same |
| 3 | The daemon looks for ended jobs every 300 ms; at 1500 ms the test of the 1 second still passes | `run` may return later than promised | the same |

## How this was found

A copy of the crate `pueue` 4.0.5 got a switch that turns on one change at a time. A copy of qrun (`main` at `6274262`)
was built with it, with `[patch.crates-io]`, and 23 integration tests about crashes, `cancel`, limits, refusals and
results ran against each change, on macOS (Darwin 27.2.0), with 45 s for each run. Without a change all 23 passed, in 26 s.
A run that was still going after 45 s was ended and counts as "hangs". Nothing of this is in the repository.

## The changes and what noticed them

Test names are shortened. "+N" means N more tests failed.

| Changed in pueue | qrun relies on it in | Noticed by |
|---|---|---|
| The log says `Task N ended:` in place of `finished with result:` | `src/results.rs` | `a_job_that_ended_while_the_queue_could_not_be_saved...` |
| "Cannot save the queue" is a warning in the log, not an error | `src/results.rs` | the same test |
| Of two queued jobs the one with the higher id starts first | `ahead`, `mark_killed` | `a_cancelled_queued_task_is_reported...` +3, one hangs |
| The queue is not saved after a job has started | `unfinished` in `src/jobs.rs` | `a_job_that_had_started_does_not_run_again...` +6 |
| `stash` does nothing | `started_though_refused` in `src/cmd.rs` | `a_job_that_was_refused_never_runs` |
| `remove` says yes for a running task | `stop` in `src/cmd.rs` | `a_task_that_starts_while_it_is_cancelled...` hangs |
| A job has no process group of its own | `src/jobs.rs` | `the_next_command_ends_what_a_crash_left` +2 |
| `PUEUE_WORKER_ID` and `PUEUE_GROUP` are not saved with the task | `is_at_place_of` in `src/jobs.rs` | `a_job_is_ended_before_the_next_one...` +3 |
| A daemon that ends leaves `pueue.pid` behind | `killed` in `src/daemon.rs` | `a_result_that_could_not_even_be_noted...` |
| The loop takes 1500 ms, not 300 | "within 1 second" in `run.md` | `every_command_sets_the_limit...` hangs, for another reason (part 3) |
| Groups with queued jobs are not paused at a start | `ensure` in `src/daemon.rs` | `every_command_sets_the_limit...` |
| Setting `pause_group_on_failure` is on by default | `settings` in `src/daemon.rs` | `a_finished_task_that_nobody_collected...` |
| Setting `compress_state_file` is on by default | all that reads `state.json` | 15 of the 23 |
| `remove` leaves the file with the output | `prune_tasks` in `src/cmd.rs` | `a_finished_task_that_nobody_collected...` |
| SIGTERM lets running jobs end first | "When the daemon goes away" | `the_queue_goes_on_after_the_daemon_was_stopped` +5 |
| `kill` sends SIGTERM, not SIGKILL | `cancel` | **none of the 23** |
| A new task gets the lowest free id | the order of jobs, `ahead` | **none of the 23** |

qrun does not use pueue's `callback`.

## 1. `cancel` with SIGTERM

Tried by hand with the changed pueue. Job 0 was `sh -c 'sh kid.sh; true'`, where `kid.sh` has `trap '' TERM` and writes
a line every 0.5 s. `cancel 0` said `cancelled task 0` after 0.3 s, and job 1 of the same group ran beside the rest:

```
old 1, old 2, old 3, next, old 4, next, old 5, next, old 6, old 7
```

No job in `tests/integration.rs` ignores SIGTERM (searched for `trap`), so the other tests will not notice either. The branch of `2026-12-24-cancelled-job-goes-on.md` sends SIGKILL itself
to all but the job's first process, which would close most of this. Not tried.

## 2. A low id that is free

pueue gives ids again, but only above those of the live tasks. With the lowest free id instead, by hand: tasks 1 to 3 wait
in `heavy`, task 0 of another group is collected, then one more job is queued in `heavy`. It ran before both that were
queued ahead of it (`late, early1, early2`). `submit` said `1 ahead`, which was true.

The feature docs say only that queued jobs "run in order" after the daemon went away ([daemon](../features/daemon.md)).
That the order is that of queueing, always, is written nowhere.

## 3. The test of "within 1 second"

`run_and_wait_return_within_a_second_of_the_end` passes with a loop of 1500 ms. Its job takes 1 s and starts in a step of
the loop, so its end is seen 0.5 s later, every time. A job that ends just after a step would wait for nearly 1.5 s. Jobs of
different lengths, 0.1 s and 1 s for example, would show it.

With the slow loop `every_command_sets_the_limit_before_queued_jobs_go_on` never ended. That a test must end by itself is
already asked for in `2026-12-24-tests-for-the-daemon.md`.

## For whoever moves the pin

- Run the suite: the table says what a failure points to. Until the two gaps have tests, read `kill_child`
  (`process_helper/unix.rs`) and `add_task` (`daemon/internal_state/state.rs`) by eye.
- qrun writes all of pueue's settings into its config, but sets only the paths and the shell command itself. The rest are pueue's
  defaults, so a new default takes effect without a word in the code.

## Open

- Linux: not run.
- All changes ran against 23 of the 152 integration tests. Only the one on `pause_group_on_failure` ran against all. So one of
  the others may notice the lowest free id. The run that would tell was cancelled while it waited in the queue.
- Changes in what pueue saves in `state.json` or answers to `status` were not tried.
