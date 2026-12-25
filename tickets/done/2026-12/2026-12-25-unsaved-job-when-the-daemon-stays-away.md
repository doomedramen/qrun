---
title: Say what may have happened to a job when the queue stays unsavable and the daemon does not come back
status: done
milestone: 2. Hardened
priority: P2
area: queue
created: 2026-12-25
raised-by: agent
owner: loop-implementer
branch: 2026-12-25-unsaved-job-when-the-daemon-stays-away
rejections: 0
blocked-by: 2026-12-25-refused-removal-is-taken-for-gone.md
---

## Problem

From the review of `2026-12-25-refused-removal-is-taken-for-gone`. All need a queue file that cannot be saved, for
example on a full disk.

1. Reproduced: the daemon starts the refused job, then dies because it cannot save that, and the queue stays
   unsavable, so the restart fails. The command prints `qrun: the daemon is not available: ...`, exit 2. The docs
   promise `the job may have run ...`, exit 125. On a disk that stays full this is the likely form of the
   uncertain case. (`queue` and `retry` in `src/cmd.rs`; `docs/features/daemon.md`, "When the queue cannot be
   saved"; point 5 of the decision record `2026-12-25-not-queued-only-when-certain.md`.)
2. By reading: if the daemon starts the job and dies before it answers `add`, the job is queued again. If that
   second `add` is refused, `not queued` is false. The decision record admits the double start under "Left".
3. Seen: a refused creation of a group prints `qrun: Failed to save state...`, exit 125, without the documented
   `not queued:`.

4. By reading, first filed as a ticket of its own: a `run` or `submit` that is killed while it takes its unsaved job
   back leaves that job in the memory of the daemon, held for up to 10 seconds. An identical command that comes in
   that time attaches to it (`queue` in `src/cmd.rs`) and prints its id. If the queue still cannot be saved after
   the 10 seconds, the daemon ends and the next one does not have the job. The id was a promise that it runs.

## Acceptance criteria

- [x] When the daemon cannot be started again after a refusal, the command says that the job may have run, exit
      125, in the documented words.
- [x] After a daemon that died before it answered `add`, a second refusal is not called `not queued`.
- [x] A refused group creation says `not queued: ...`.
- [x] A test for 1 and 3 that does not depend on timing and fails on the commit before the change; for 2 a test
      if the daemon can be made to die at that moment, else the log says how it was checked.
- [x] `run` and `submit` print the id of an identical queued job only if that job is in the queue file, or the daemon
      can save the queue at that moment. Otherwise one line, exit 125, that does not say more than is known. A test
      that fails on the commit before the change.
- [x] `docs/features/daemon.md` and the decision record agree with the code.

## Log

- 2026-12-25: filed from the review of `2026-12-25-refused-removal-is-taken-for-gone`.
- 2026-12-25: took in `2026-12-25-attach-to-a-job-that-was-never-saved`, which needs the same code.
- 2026-12-25: `queue` in `src/cmd.rs` remembers that a daemon was asked to queue the job, and whether that daemon is
  gone with it. No other daemon after that, or a second refusal: `qrun: the job may have run, or may run later ...`,
  exit 125. A refused group: `not queued: ...`. An identical job is attached to only if its label is in the queue file
  or the daemon can save the queue now (`keep`); otherwise the same uncertain line, without an id.
  [Decision](../../docs/decisions/2026-12-25-doubt-about-a-job-is-kept.md), which also names what is left: the
  double start in point 2 is still possible, only the line about it is right.
- 2026-12-25: four new tests, none of which relies on timing. For 1, the daemon ends by itself because it cannot save
  the end of another job while the request to hold the refused job is on its way:
  `a_refused_job_may_have_run_if_no_daemon_can_be_started`. For 2, it is killed when the request to queue the job
  has been sent and before the daemon gets it, and a daemon started by hand refuses the second one:
  `a_job_that_was_lost_with_the_daemon_is_not_called_not_queued`. That the first daemon has really started the job
  is not shown, as the command cannot see it. For 3 `a_job_whose_group_cannot_be_saved_is_not_queued`, for 4
  `only_a_job_that_is_saved_is_attached_to`, where the test gives the daemon the unsaved job itself.
  `cargo test --test integration -- NAMES` with `src/` from before this ticket: 0 passed, 4 failed; with the new one: 4 passed.
- 2026-12-25: checks: `cargo build`, `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check` pass.
  `scripts/q run -g heavy -- cargo test`: exit 0, 175 integration tests, no failure (task 505). The same on Linux in
  the machine `qrun-linux`: exit 0, 173 integration tests, no failure (task 506). After that `main` moved only by a
  change of ticket state, and the branch was rebased onto it.
- 2026-12-25: merged. Review of a7c9179: approve, no follow-up tickets; its nit on exit codes in `docs/features/daemon.md` is put right. A run or submit that cannot tell says that the job may have run (exit 125), and attaches only to a saved job. After the rebase onto `main`: `cargo build`, `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check` pass; `scripts/q run -g heavy -- cargo test`: exit 0, 175 integration tests, no failure (task 519).
