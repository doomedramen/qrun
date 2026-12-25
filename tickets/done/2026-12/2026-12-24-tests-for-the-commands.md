---
title: Name a test for every statement about the commands
status: done
milestone: 2. Hardened
priority: P2
area: tests
created: 2026-12-24
raised-by: agent
owner: loop-implementer
branch: 2026-12-24-tests-for-the-commands
rejections: 0
blocked-by: 2026-12-24-closed-pipe-exit-code.md, 2026-12-24-long-lines-unbounded-output.md, 2026-12-24-job-that-calls-qrun-hangs.md, 2026-12-24-job-that-never-started.md, 2026-12-24-small-cli-faults.md, 2026-12-24-uncollected-tasks-stay-for-ever.md, 2026-12-24-first-status-shows-no-queue.md, 2026-12-24-notes-of-run-and-submit.md, 2026-12-24-what-run-refuses-and-prints.md, 2026-12-24-cancel-while-queue-cannot-be-saved.md, 2026-12-25-refused-removal-is-taken-for-gone.md, 2026-12-25-cancel-says-cancelled-of-a-job-that-ran.md, 2026-12-25-unsaved-job-when-the-daemon-stays-away.md
---

## Problem

The milestone asks that every statement of behaviour in `docs/features/` is covered by a named test, and
that the cases of the research audit cannot produce anything on the "Must never happen" list. There are
about 75 integration tests, but nobody has compared them with the docs one by one. "Works when" names
some tests in `run.md`, `submit-wait.md`, `cancel.md` and `log.md`, and is missing in `status.md` and
`groups.md`.

## Acceptance criteria

- [x] `run.md`, `submit-wait.md`, `status.md`, `log.md`, `cancel.md` and `groups.md` in `docs/features/`
      each end with "Works when" in the form that `docs/README.md` ("Writing a doc") describes. Every
      statement was looked at, and the test named for it fails if the statement is made false.
- [x] Statements without a test get one. The log lists the tests that were added.
- [x] A statement that turns out to be untrue is repaired in the code if that is small. Otherwise it is a
      new ticket, `P1` if it is on the "Must never happen" list.
- [x] A test in `tests/` fails when a "Works when" section names a test that does not exist, or when a
      feature doc has no such section. `daemon.md` is left out of the second check until
      `2026-12-24-tests-for-the-daemon.md` adds its section.
- [x] The log has a table of the 14 edge cases in `docs/research/2026-12-24-spec-research.md`: for each the
      test that shows it is gone, or why it cannot happen any more. Case 5 (dedupe ignores the
      environment) stays so: the human chose a clearer note instead
      (`docs/decisions/2026-12-24-review-pack-recommendations.md`, 2).
- [x] A test ends `run` with a signal while its job is queued, and another while it runs. The job runs
      once, and the same command attaches to it and gets its result.
- [x] The whole suite still takes less than 5 minutes in the queue (`.loop/local.md`). The log gives the
      time.
- [x] `>> /dev/stderr`, described in `docs/features/log.md`, has a test. In the table of
      `docs/decisions/2026-12-24-a-job-can-empty-its-own-log-on-linux.md`, the `tee` row reads `oops`, 3888 NUL
      bytes, `oops`, `last`.
- [x] A test cancels a job with a child that ignores SIGTERM (`trap '' TERM`), and the next job of the group sees that
      nothing of it is left. It fails when pueue's `kill` sends SIGTERM.
- [x] `docs/features/groups.md` says in which order the jobs of a group start: as they were queued. A test shows it also
      when a task with a lower id in pueue was collected before the last one was queued.
- [x] `run_and_wait_return_within_a_second_of_the_end` fails with a daemon that looks for ended jobs only every
      1500 ms. Now it passes, because its job always ends at the same point between two looks.

## Notes

- "Under Gemini CLI" in `run.md` and `status.md` is built in milestone 3 and is left out here.
- `docs/goals.md`, "Quality bar", says when a unit test is enough.
- One test may cover several statements. Do not write one per sentence where an existing test already
  fails for it.

## Log

- 2026-12-24: filed in the plan of milestone 2. It comes after the tickets that change these docs.
- 2026-12-24: waits for the two tickets on the notes that the human chose; case 5 is answered.
- 2026-12-24: criterion on `>> /dev/stderr` added from the review of `2026-12-24-linux-dev-stderr-empties-log`.
- 2026-12-24: from the review of `2026-12-24-small-cli-faults`: in `tests/integration.rs` the comment "A call
  answered with the one line..." sits on `status_has_one_line_for_a_command_with_newlines` (near line 1154) and
  belongs to `status_prints_the_table_again_after_five_minutes`; move it. No doc names the new tests for `status`
  and `QRUN_CONFIG`; name them in "Works when".
- 2026-12-25: three criteria added from the research turn on the pueue boundary
  (`docs/research/2026-12-25-what-breaks-if-pueue-changes.md`), which also says how to change pueue for a trial.
- 2026-12-25, implementer. Every statement of the six docs was compared with the tests, mostly by reading. "Works when"
  now goes section by section, and says what is not tested and why. `tests/docs.rs` checks the names and the sections
  (`docs/README.md`, "Writing a doc", says how it reads them). Two things were untrue: "After the job" in
  `run.md`, which is not built yet and has its ticket (`2026-12-24-end-what-a-finished-job-leaves.md`), and what `cancel`
  can say on macOS (below). Two unit tests
  in `src/fmt.rs` got a name that says something.

  Tests added in `tests/integration.rs`:

  | Doc | Tests |
  |---|---|
  | `run.md` | `without_a_number_of_lines_the_last_60_are_printed`, `a_job_runs_in_the_directory_that_was_named`, `a_job_can_begin_with_a_variable_or_be_a_builtin_of_the_shell`, `a_job_has_the_limits_of_the_daemon_and_not_those_of_the_caller`, `a_command_that_is_too_long_is_not_started`, `the_result_line_has_a_colour_on_a_terminal`, `a_result_says_how_long_the_job_has_waited_and_run` (also every field of the `.json`), `a_signal_that_a_shell_has_seen_is_a_failure`, `only_the_same_command_in_the_same_directory_and_group_is_attached_to`, `a_job_that_clears_its_environment_is_not_refused`, and for a `run` ended by a signal (SIGTERM and SIGKILL) `a_run_that_is_killed_leaves_its_queued_job_in_the_queue`, `a_run_that_is_killed_leaves_its_running_job_alone` |
  | `status.md` | `the_table_has_a_line_for_each_task_and_the_json_all_of_it`, `a_terminal_gets_the_table_every_time`, `a_status_without_a_daemon_says_nothing_about_the_queue` |
  | `log.md` | `only_linux_lets_a_message_take_the_place_of_other_output` (`>> /dev/stderr`), `a_saved_result_needs_no_daemon`, `saved_files_are_deleted_after_a_week`, `a_result_whose_log_was_deleted_is_gone` |
  | `groups.md` | `jobs_start_in_the_order_in_which_they_were_queued`, `a_bad_config_stops_only_the_commands_that_queue` |
  | `cancel.md` | `a_job_that_ignores_sigterm_is_ended_before_the_next_one_starts`, `a_paused_task_can_be_cancelled`, `if_the_record_of_a_job_cannot_be_read_only_its_process_group_is_ended`, `a_job_that_the_system_ends_while_it_is_cancelled_is_cancelled` (macOS), `a_cancel_that_loses_the_daemon_before_the_removal_keeps_the_result` |

  Changed: `run_and_wait_return_within_a_second_of_the_end` (two lengths of job; a try that is late on a busy machine
  is repeated), `a_group_that_is_not_in_the_config_gets_limit_1` (also `heavy`).

  Repaired in `src/cmd.rs`: a new test failed once in about 110 rounds with `had already ended, killed (exit 137)` for a job
  that `cancel` itself had ended. macOS sends SIGHUP to a stopped process group that it takes for orphaned, and the
  daemon can see that end before it is asked for the kill. The new test for it failed before the change. The rest of
  the finding, which can be an overlap for some milliseconds, is `2026-12-25-macos-ends-a-stopped-job-early.md`, P1.

  Tried against a pueue 4.0.5 with one change at a time, on macOS; without a change all of them pass:

  | Change in pueue | Test that fails |
  |---|---|
  | `kill` sends SIGTERM | `a_job_that_ignores_sigterm_is_ended_before_the_next_one_starts`, before and after `2026-12-24-cancelled-job-goes-on` was merged |
  | A new task gets the lowest free id | `jobs_start_in_the_order_in_which_they_were_queued` (`third, first, second`) |
  | The loop takes 1500 ms | `run_and_wait_return_within_a_second_of_the_end` (a job of 0.1 s) |

  The 14 edge cases of `docs/research/2026-12-24-spec-research.md`:

  | | Case | Shown by, or why not any more |
  |---|---|---|
  | 1 | Output that is not UTF-8 is lost | `output_is_saved_byte_for_byte` |
  | 2 | Several waiters race | `several_waiters_all_get_the_result` |
  | 3 | An id is used again | `every_task_has_an_id_and_saved_files_of_its_own`, `wait_log_and_cancel_leave_a_later_job_alone` |
  | 4 | `cancel` ignores a failed removal | `a_cancel_that_the_daemon_refuses_leaves_no_result`, `a_task_that_starts_while_it_is_cancelled_is_killed` |
  | 5 | Dedupe attaches to a stashed task; a paused group blocks; the environment is ignored | Stashed: the daemon is private, and only a `cancel` or a refused job holds a task, for 10 s at most: `a_cancel_that_dies_leaves_the_job_in_its_place`. Paused: every command resumes a group: `every_command_sets_the_limit_before_queued_jobs_go_on`. Environment: stays so, by the human's choice of a clearer note: `the_attached_note_says_whether_the_job_has_started` |
  | 6 | A signal looks like a cancel | The code 137 stays, pueue does not give the signal; `run.md` says what it can mean. `cancel` itself tells them apart: `cancel_says_that_a_job_had_already_ended`; what a shell has seen: `a_signal_that_a_shell_has_seen_is_a_failure` |
  | 7 | `log --print \| head` panics | `the_other_commands_say_nothing_when_stdout_is_closed` |
  | 8 | A long line is printed whole, with its codes | `a_long_line_is_cut_and_the_log_keeps_it`, `a_report_has_at_most_25000_characters_by_default`, `a_cut_line_does_not_colour_what_comes_after_it` |
  | 9 | The log is held in memory | `a_log_is_never_held_in_memory` |
  | 10 | Two tasks share a file name | `every_task_has_an_id_and_saved_files_of_its_own` |
  | 11 | A log that cannot be saved loses the exit code | `a_log_or_result_that_cannot_be_saved_leaves_the_task_in_the_daemon`: 125, and the next `wait` gives the job's own |
  | 12 | Every failure is "daemon is not running"; an unreadable config is empty | `an_error_answer_from_the_daemon_is_one_line`, `config_that_cannot_be_read_is_one_line` |
  | 13 | A limit of 2^32 is no limit | `a_limit_has_32_bits` in `src/config.rs` |
  | 14 | The lock blocks for ever; what nobody collects stays | `a_frozen_daemon_does_not_block_for_ever`; `a_finished_task_that_nobody_collected_is_removed_after_a_week` |

  Checks, on the final state. macOS: `scripts/q run -g heavy -- cargo test` exit 0, 100 unit, 2 docs, 209 integration and
  4 `q` tests, **1m24s** in the queue (task 530). Linux: the same in `qrun-linux`, exit 0, 100, 2, 206 and 4, 1m09s
  (task 529). `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check`: clean.
  A trial by hand of the macOS finding was refused by a safety check, because its script ended with an `rm -rf` of the
  trial's folder. It was not run; a temporary test in the suite showed the same.
- 2026-12-25, merger: merged. Every statement of behaviour in the six docs of the commands has a named test or says why not; `cancel` on macOS says `cancelled` also when the system ends the stopped job first. Review at 4431ebc: approve with changes, nothing blocking. After rebase on `main`: `cargo build`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check` exit 0; `scripts/q run -g heavy -- cargo test` exit 0 (task 542).
