---
title: Print which task a saved result belongs to in wait and log
status: done
milestone: 1. Agreed behaviour
priority: P1
area: logs
created: 2026-12-24
raised-by: agent
owner: loop-implementer
branch: 2026-12-24-saved-result-line
rejections: 0
blocked-by: 2026-12-24-report-cancelled-queued-task.md
---

## Problem

pueue reuses task ids. `wait ID` and `log ID` on an id that is no longer in pueue
answer from the newest saved result for that id, which may be an older, unrelated
task. Nothing in the output shows which task it was. `docs/features/log.md` ("Which
task") requires one extra line.

## Acceptance criteria

- [x] `wait ID` answering from a saved result prints, first on stdout,
      `qrun: saved result of task ID, created YYYY-MM-DD HH:MM:SS: COMMAND`, with the
      creation time in local time and the command cut as `status` cuts it; newlines in
      the command are shown as spaces.
- [x] `log ID --print` prints the same line first on stdout. `log ID` without
      `--print` prints it on stderr and only the path on stdout.
- [x] `run`, and a `wait` that blocked until the task finished, do not print the line,
      also when they read the saved file.
- [x] A `.log` whose `.json` is missing or unreadable: `log` gives the path without
      the line; `wait` answers `task ID is gone`, exit 125.
- [x] The name of a saved result (`.log` and `.json`) is unique, for example by using
      milliseconds, so that a later task with a reused id never overwrites an earlier
      one's files, also when both fall in the same second.
- [x] `saved_result` in `src/cmd.rs` compares the `created_at` in the `.json`, so a
      waiter never reports the result of another job that had the same id.
- [x] The name of a saved result, and which one is the newest for an id, do not depend on
      the time zone of the calling process or on a change of the clocks. Two waiters on one
      task, one with `TZ=UTC` and one with `TZ=Asia/Tokyo`, both get its result; today one
      gets `task ID is gone`, exit 125. If the name is no longer in local time,
      `docs/features/log.md` says so.
- [x] Tests cover each criterion; each fails on the commit before the change.
- [x] `README.md` mentions the line where it describes `wait` on a collected task; the
      "Not yet built" note is removed from `docs/features/log.md`.

## Notes

`docs/features/log.md`, `docs/features/submit-wait.md`. Blocked by the cancel ticket
because both change `saved_result` and `read_meta` in `src/cmd.rs`.

## Log

- 2026-12-24: filed.
- 2026-12-24: from the review of `2026-12-24-typed-pueue-client.md`, raised to P1
  (correctness, older than that branch; edge case 10 in
  `docs/research/2026-12-24-spec-research.md`). Saved files are named by whole second plus
  id, and ids are reused, so a later task overwrites an earlier one's `.log` and `.json`:
  six short `qrun run` in a row left only 3 results. From reading only: `saved_result`
  never compares `created_at`, so a second waiter could report another job's result.
- 2026-12-24: from the research turn on races and identity
  (`docs/research/2026-12-24-one-id-two-jobs.md`, parts 2 and 3): the criterion on time zones
  added. The case that was known from reading only has now been run: an attached `run` whose
  job passed printed `failed (exit 7)`, the result of another job of the same second and id. The
  finding has the recipe (`kill -STOP` on the waiter). An id that is given to a second, live
  job is a ticket of its own, `2026-12-24-id-names-another-job.md`.
- 2026-12-24: done. `wait` and `log` print the "saved result" line; saved files are named
  `YYYYMMDD-HHMMSS.UUUUUUZ-ID` (UTC, microseconds,
  [decision](../../docs/decisions/2026-12-24-saved-result-names-in-utc.md), to review);
  `saved_result` compares `created_at`; creation times are UTC values in `src/pueue.rs`
  instead of text in the caller's time zone. Docs: `log.md`, `architecture.md`, README.
  Evidence:
  - The four new integration tests and three changed ones on `main`'s `src/`
    (`git checkout main -- src`, `cargo test --test integration -- <the seven names>`):
    0 passed, 7 failed. For example `[1, 3, 5, 6]` instead of six results, `task 0 is gone`
    for `TZ=UTC`, and `ok (exit 7)` from another task's `.json`. The parts that say the line is
    absent held before too; they sit in the test that also asks for the line. The unit test of
    the file name was not run on the old source: its function is new.
  - `cargo build`: ok. `cargo clippy --all-targets -- -D warnings && cargo fmt --check`: ok.
  - `agentq run -g heavy -- cargo test` (through a script that changes to the worktree), three
    runs. First: `output_is_saved_byte_for_byte` failed, because `log --print` now starts with
    the line; test adapted. Second, with that fixed: only
    `commands_do_not_fail_while_the_daemon_stops` failed (`tests/integration.rs:733`, no pid),
    the known failure of `2026-12-24-daemon-stop-test-fails-without-pid.md`. Third, same
    code: 31 unit and 58 integration tests passed, exit 0.
- 2026-12-24: merged. `wait` and `log` now say which task a saved result belongs to, and saved results are named uniquely and in UTC. Review verdict: approve, no follow-ups. The reviewer did not rerun the new tests against the old source; that they fail there rests on the implementer's log. After rebase on `main`: `cargo build` ok; `agentq run -g heavy -- cargo test` exit 0, 58 passed; `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check` exit 0.
