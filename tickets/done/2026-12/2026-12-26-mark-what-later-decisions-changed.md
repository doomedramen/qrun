---
title: Say in each decision record which of its points a later one has changed, and correct four stale remarks
status: done
milestone: 2. Hardened
priority: P2
area: docs
created: 2026-12-26
raised-by: agent
owner: loop-implementer
branch: 2026-12-26-mark-what-later-decisions-changed
rejections: 0
---

## Problem

When a later decision changes a part of an older one, the older record says so in its `Status` (six do, for example
`2026-12-24-which-processes-belong-to-a-job.md`). Nine records lack that. Seven of them wait for the human's review, who would
accept points that no longer hold. The program and the feature docs follow the newer records.

Evidence, with what each record says and what holds now:
`docs/research/2026-12-26-decisions-to-review-against-the-program.md`.

It is filed for milestone 3 because nothing in milestone 2 depends on it. It is most useful before the review pack of milestone 2
is built.

## Acceptance criteria

Only the `Status` of a record changes, not its text. What stands before the `;` stays.

- [x] The `Status` of each of these says which point was changed, and by which record:

  | Record | Point | Changed by |
  |---|---|---|
  | `2026-12-24-report-of-a-job-that-never-started.md` | 4, the word `error` | `2026-12-24-results-the-queue-file-lacks.md` |
  | `2026-12-24-refuse-the-wait-that-closes-a-circle.md` | "Nobody is refused by a guess" and "may run without qrun" | `2026-12-24-what-a-refused-command-is-told.md` |
  | `2026-12-24-how-a-finished-job-is-cleaned-up.md` | "What"; and "When the daemon dies" | `2026-12-24-which-processes-belong-to-a-job.md`; `2026-12-25-a-finished-job-is-cleaned-up-as-pueue-notes-its-end.md` |
  | `2026-12-24-results-the-queue-file-lacks.md` | 5 | `2026-12-25-cancel-has-the-queue-saved-first.md` (3) and `2026-12-25-not-queued-only-when-certain.md` |
  | `2026-12-24-how-a-cut-line-looks.md` | 2 | `2026-12-24-what-a-report-leaves-out.md` |
  | `2026-12-24-limit-on-the-whole-report.md` | 3, the path in the header | `2026-12-24-details-of-the-notes.md` |
  | `2026-12-24-milestone-2-details.md` | 2 | `2026-12-24-limit-on-the-whole-report.md` and `2026-12-24-how-a-cut-line-looks.md` |
  | `2026-12-24-end-jobs-of-a-dead-daemon.md` | "A job that leaves its process group is not ended" (beside the two changes it names) | `2026-12-24-which-processes-belong-to-a-job.md` |
  | `2026-12-24-cancelled-result-of-lost-daemon.md` | "The result is deleted only when the task is seen to be still there" | `2026-12-25-cancel-has-the-queue-saved-first.md` (2) and `2026-12-25-cancel-holds-a-queued-job-first.md` (2) |

- [x] `docs/decisions/README.md` says that a record of which only a part was changed keeps its status, followed by the part and
      the newer record, and that whoever writes the newer record adds it.
- [x] `STATUS.md` no longer says "not yet looked at" (twice, milestone 2), "not yet run there" and "not yet run on Linux"
      (milestone 1).
- [x] `docs/features/run.md`, "After the job", agrees with `docs/features/daemon.md`, "What a job leaves running": also what the
      rest of the process group has started is ended. `docs/features/cancel.md` no longer says "an qrun error".

## Notes

- `2026-12-25-group-with-a-process-of-another-user.md` changes the status of two other records. Start after it is merged.

## Log

- 2026-12-26: filed by the research turn on docs against code.
- 2026-12-26 (orchestrator): moved to milestone 2, so that the review pack asks for approval only of points that still hold.
- 2026-12-26 (implementer): each row was checked against both records and the feature docs. All nine are right. Three were
  not complete, and the status names these points too:
  - `how-a-finished-job-is-cleaned-up`: that all that has left the process group goes on (`which-processes-belong-to-a-job`).
  - `how-a-cut-line-looks`: point 3, for NUL bytes side by side (`what-a-report-leaves-out`, 3).
  - `end-jobs-of-a-dead-daemon`: a job that ended just before the daemon died can keep its result
    (`a-finished-job-is-cleaned-up-as-pueue-notes-its-end`), and on macOS a process of another user can be read
    (`a-process-of-another-user-can-be-the-jobs-on-macos`, written after the table).
  Evidence for `STATUS.md`: `gh run view 51927575890 --json jobs,conclusion,headSha` (`main` at `c5ff458`) says `success` for macOS,
  Linux with and without a systemd user manager, and the oldest supported Rust. The crash tests, such as
  `a_job_is_ended_before_the_next_one_starts_after_a_crash`, are not limited to macOS.
  Checks: `cargo build`, `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check` pass; `cargo test --test docs`: 2 passed.
  The whole suite was not run, as only docs changed; that is left to the merger.
  Left as it is: "an qrun error" also stands in the text of `2026-12-24-cancelled-exit-130.md`, and the text of a record is not changed.
- 2026-12-26 (implementer): added the reviewer's follow-ups, each checked against both records: the status of `how-qrun-tells-a-sandbox`, `how-a-cut-line-looks` (3) and both records on a finished job (the 3 seconds). `cargo test --test docs`: 2 passed.
- 2026-12-26 (merger): merged. The status of the decision records now names the points later ones changed, the decisions README says who
  adds that, and stale remarks in `STATUS.md`, `run.md` and `cancel.md` are corrected. Review: approve with changes (2df3024); the
  follow-ups (5130d26) change only `Status` lines and this log. Rebased on `main` at 59969f5: `cargo build`,
  `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check` and `cargo test --no-run` exit 0;
  `scripts/q run -g heavy -- cargo test` exit 0 (task 705).
