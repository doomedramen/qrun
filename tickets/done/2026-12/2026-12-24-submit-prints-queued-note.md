---
title: Make submit print the queued note on stderr
status: done
milestone: 1. Agreed behaviour
priority: P2
area: cli
created: 2026-12-24
raised-by: agent
owner: loop-implementer
branch: 2026-12-24-submit-prints-queued-note
rejections: 0
blocked-by: 2026-12-24-built-in-daemon.md
---

## Problem

`run` writes `qrun: queued task ID in group GROUP` to stderr; `submit` does not.
`docs/features/submit-wait.md` requires the same note from both.

## Acceptance criteria

- [x] `submit` writes the note to stderr before it prints the id; stdout is still the
      id alone.
- [x] On a dedupe attach it writes the "attached" note, as today, and not the
      "queued" note.
- [x] An integration test checks stdout and stderr for both cases and fails on the
      commit before the change.
- [x] The "Not yet built" note is removed from `docs/features/submit-wait.md`.
- [x] An error from the daemon never shows pueue's own number. Today, when the daemon refuses a removal, `qrun cancel 91` prints `qrun: The command failed for tasks: 1` (`exchange` in `src/pueue.rs`, passed on by `stop` in `src/cmd.rs`). The message names qrun's id.
- [x] A task that was added with a `pueue` client, not by qrun, cannot share an id with a job of qrun. Today one without a label goes by its pueue id, and one labelled `90 nightly` shared id 90 with a live job. Only a label with qrun's own mark gives an id. If keeping the others apart takes more than a few lines, `docs/architecture.md` ("Task identity") names the exception instead.
- [x] A test covers `newest_log_file` choosing the newest of several saved results with one id, which `docs/features/log.md` promises for files from an older qrun. Two hand-written results are enough.

## Notes

`cmd::submit` and `note_queued` in `src/cmd.rs`.

## Log

- 2026-12-24: filed.
- 2026-12-24: three criteria added (pueue's number in daemon errors, ids of tasks added with a `pueue` client, a test for `newest_log_file`), from the review of `2026-12-24-id-names-another-job`.
- 2026-12-24 (implementer): done.
  - `submit` calls `note_queued`, as `run` does.
  - `Client::kill` and `Client::remove` answer a refusal with
    `qrun: the daemon refused to remove task ID` (or `kill`), with qrun's id. pueue's reason is
    dropped. Errors of other requests (add, limits, resume) still carry the daemon's reason.
  - Ids: only a label `N qrun-...` gives one. Every other task goes by 1000000000 plus its pueue
    id. That took a few lines, so no exception is named; the scheme is described in
    "Task identity", decision `2026-12-24-ids-of-tasks-qrun-did-not-queue.md` (agent, to review).
    This includes tasks of a qrun from before ids were numbers.
  - Checks: `cargo build`; `cargo clippy --all-targets -- -D warnings && cargo fmt --check`,
    clean; `scripts/q run -g heavy -- cargo test`, exit 0 (33 unit, 70 integration, 6 `q`).
  - With `src/` of the commit before (`git checkout main -- src`), `scripts/q run -g heavy --
    cargo test --test integration -- submit_ every_command_starts a_task_that_qrun_did
    a_cancel_that_the_daemon the_newest_of`: 5 fail, among them `submit_then_wait_and_dedupe`
    (stderr empty), and `a_cancel_that_the_daemon_refuses_leaves_no_result` (`The command failed
    for tasks: 1`). `the_newest_of_several_saved_results_with_one_id_counts` passes there, since
    it covers behaviour that was right; it fails with `.min()` in `newest_log_file`.
  - For the merge with `2026-12-24-daemon-crash-overlap`: git finds no conflict, but its test
    `a_job_does_not_notice_that_it_is_recorded` adds a task without a label and then runs
    `wait 0`. Once both are in, that has to be `wait 1000000000`. Found by reading, the merged
    tree was not tested.
- 2026-12-24 (merger): closed. `submit` writes the "queued" note on stderr, a daemon refusal names qrun's id, and tasks qrun did not queue go by 1000000000 plus their pueue id. Review verdict: approve with changes. The reviewer did not rerun the new tests against the old source; that they fail there rests on the implementer's log. After rebase onto `main`: `cargo build`, exit 0; `scripts/q run -g heavy -- cargo test`, `qrun: task 19 ok (exit 0), waited 0.2s, ran 24s`; `cargo clippy --all-targets -- -D warnings && cargo fmt --check`, exit 0.
