---
title: Keep the last task id when the disk is full
status: done
milestone: 2. Hardened
priority: P2
area: queue
created: 2026-12-24
raised-by: agent
owner: loop-implementer
branch: 2026-12-24-full-disk-empties-last-id
rejections: 0
---

## Problem

`next_id` in `src/cmd.rs` writes `last-id` with `fs::write`, which empties the file before it writes. On a
full disk the command fails (`cannot write .../last-id: No space left on device`, seen on a full APFS image)
and the file may be left empty. After that only live tasks and saved results count, so an id whose
result was pruned or deleted can be given again. `docs/architecture.md`, "Task identity", allows that only
when a result and `last-id` are both gone.

## Acceptance criteria

- [x] When `last-id` cannot be written, it keeps its old content, and nothing is queued: one line, exit 125.
- [x] A test that fails on the commit before the change.
- [x] The reason of a `not started` job that could not be recorded says why recording failed, with the shell's own
  error (for example a deleted directory or a full disk). A test checks it.

## Notes

- The other files that both versions share keep their form (`docs/architecture.md`, "Two versions at once").
- That the file was empty was concluded from the code. The trial did not look at it.

## Log

- 2026-12-24: filed while working on 2026-12-24-queue-file-cannot-be-saved.md.
- 2026-12-24 (merger): criterion added from the review of `2026-12-24-what-run-refuses-and-prints`: `not_recorded` in `src/jobs.rs` drops the shell's own error (`sh: line 5: ...: No such file or directory`), so the reason no longer says why recording failed.
- 2026-12-25 (implementer): done on the branch.
  - `next_id` writes the number over the old one in the same file (`overwrite` in `src/cmd.rs`), without emptying it
    first. No temporary file and rename: that needs the right to create a file in `daemon/`, and a file made by root
    could not be written by the user's older qrun, which writes in place. The lock is a file of its own and is not
    affected. The form of `last-id` is the same.
  - The reason of a job that could not be recorded has the shell's own lines in parentheses. What such a job prints is
    unchanged, so old and new commands and daemons still understand each other.
  - Tests: `an_id_does_not_come_back_after_the_last_one_could_not_be_written` (a file size limit of 0 takes the place
    of the full disk: the file can be opened and emptied, but not written), `a_job_does_not_run_when_the_records_were_deleted`
    (now checks the shell's error), and, on macOS,
    `launchd::a_command_that_may_create_no_file_beside_the_queue_can_queue`, which passes on the old code too and
    guards against a rename. With the source of `main` and the new tests the first two fail (`left: "" right: "0"`,
    the emptied file; no error in the reason). With the change they pass. Both in job 380 of the queue.
  - Really full disks, by hand. APFS image of 24 MB, five tries with the old qrun: `cannot write .../last-id: No space
    left on device`, but the file kept its number, so there the system refuses before it empties the file. The Problem
    above did not show there; the test with the limit does show it. New qrun, six tries: the number is written in place
    (`[9]` to `[10]` and on), then the daemon refuses the job because it cannot save its queue (`not queued`, exit 125).
    The last number was still there after unmounting and mounting the image. tmpfs of 2 MB in a container
    (Ubuntu 24.04): both versions write the number, then `not queued`, exit 125. So on a full disk an id is now
    skipped, not given twice.
  - The reason with `jobs/` on a full disk: `(sh: line 5: PATH: No space left on device)` on macOS, `(sh: 2: printf:
    printf: I/O error)` with dash, whose own words say no more. With `jobs/` emptied, dash:
    `(sh: 2: cannot create PATH: Directory nonexistent)`.
  - Checks, on the source of commit a2cc1ad: `cargo build`, `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check` pass.
    `scripts/q run -g heavy -- cargo test --no-fail-fast` on macOS: exit 0 (job 382; 81 unit, 157 integration, 4 `q`).
    The same suite in `qrun-linux` (dash), through the queue: exit 0 (job 385; 148 integration, 4 `q`); clippy passes there.
- 2026-12-25 (merger): closed. `last-id` is written over in place, so it keeps its number when it cannot be written, and the reason of an unrecorded job gives the shell's error. Approved in review. Rebased onto `main`: `cargo build`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check`, `cargo run -- status` exit 0; `scripts/q run -g heavy -- cargo test` exit 0 (job 392).
