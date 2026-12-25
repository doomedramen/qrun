---
title: Give every integration test a QRUN_HOME that no other test has
status: done
milestone: 2. Hardened
priority: P2
area: tests
created: 2026-12-24
raised-by: agent
owner: loop-implementer
branch: 2026-12-24-tests-that-share-a-home
rejections: 0
---

## Problem

`Env::new(NAME)` in `tests/integration.rs` makes the test's `QRUN_HOME` from NAME and the process id of
the test program. Two tests with the same name that run at the same moment therefore share one daemon and
one queue, and the first that ends deletes the directory of the other. `cargo test` runs them in parallel,
so they fail now and then, with messages that look like faults of the queue.

Seen once: two tests named `unread` (one was new and has another name now). One found the job of the
other in its `status`. These pairs are still there on macOS:

- `pipe`: `the_daemon_keeps_no_file_of_the_caller_open`,
  `a_job_that_reads_its_input_only_from_a_pipe_does_not_read_it`
- `long`: `a_socket_path_that_is_too_long_is_one_line`, `a_long_line_is_cut_and_the_log_keeps_it`
- `same`: `a_job_does_not_notice_that_it_is_recorded`, `every_task_has_an_id_and_saved_files_of_its_own`
- `other`: `a_waiter_does_not_report_the_result_of_another_task`,
  `only_a_daemon_that_has_ended_is_replaced`
- `refuse`: `a_sandboxed_command_starts_only_a_daemon_that_launchd_knows`,
  `a_cancel_that_the_daemon_refuses_leaves_no_result`

## Acceptance criteria

- [x] Two calls of `Env::new` in one run of the tests never give the same directory, also with the same
      name (a counter in the name, for example, or a panic if the directory is there).
- [x] The path of the daemon's socket stays short enough (see the comment at `Env::new`).

## Notes

- Found while working on `2026-12-24-unreadable-queue-file.md`. Names made with `format!` were not checked.

## Log

- 2026-12-24, implementer: `Env::new` puts a number after the process id, which counts the calls in one run
  (`q-NAME-PID-NUMBER`), and makes the directory with `create_dir`, so it panics if the directory is there.
  No test changed: those that use two homes call `Env::new` with two names. The new test
  `tests_with_the_same_name_share_no_home` makes two with one name, and drops the first. Names made with
  `format!` are covered as well, because the number does not depend on the name. A sixth pair on macOS,
  which the ticket does not list, was `ended`.
- Length of the socket's path: the temporary directory of macOS (49) + `q-` (2) + the longest name (12,
  `lower-status`) + `-` and a process id of 5 digits (6) + `-` and a number of 3 digits (4) +
  `/daemon/socket` (14) = 87 bytes. macOS allows 103, Linux 107, where `/tmp/` is shorter still.
- Evidence: `cargo build`, `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check`: exit 0.
  `scripts/q run -g heavy -- cargo test` (task 316): exit 0, 149 passed in `tests/integration.rs` and 4 in
  `tests/q.rs`. Only run on macOS.
- 2026-12-25 (merger): closed. Every test gets a `QRUN_HOME` of its own. On the rebased branch `cargo build`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check` and `cargo run -- status` exit 0, and `scripts/q run -g heavy -- cargo test` exit 0 (task 363). Review: approved.
