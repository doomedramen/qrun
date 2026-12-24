---
title: Report the true result when the daemon cannot save its queue
status: done
milestone: 2. Hardened
priority: P1
area: daemon
created: 2026-12-24
raised-by: agent
owner: loop-implementer
branch: 2026-12-24-queue-file-cannot-be-saved
rejections: 0
---

## Problem

When pueue cannot write `state.json` (a full disk, for example), two things on the "Must
never happen" list in `docs/goals.md` follow:

- **Wrong exit code.** If a job ends at that moment, the daemon kills every other running
  job and ends. The next daemon takes the finished job for killed: a job that passed is
  reported as `killed (exit 137)`.
- **Doubled job.** `submit` and `run` fail with exit 125 and give no id, but the job is in
  the queue and runs. Whoever submits it again after that runs it twice.

Steps to see the first: `qrun submit -- sh -c 'sleep 3; exit 0'`, then within 3 seconds
`touch P; chmod 000 P`, where P is `$QRUN_HOME/daemon/state.json.partial`. Wait until the job
has ended, `chmod 600 P`, then `qrun wait 0`. For the second, block P before the `submit`,
while the daemon runs.

## Acceptance criteria

- [x] A job that ended with exit 0, or with a code of its own, while the queue could not be
      saved is never reported as killed. Either its own code is reported, or one line says
      that the result is not known, exit 125.
- [x] When `run` or `submit` says that the job was not queued, the job does not run.
- [x] Once the file can be written again, the next command works with no repair by hand, and
      jobs that were queued are still there.
- [x] When the log or the result of a finished job cannot be saved, `run` and `wait` say so in one line,
      exit 125, and the task stays in the daemon: a `wait` after the disk has room again gives the job's
      own result. (`finalize` in `src/cmd.rs` seems to do this; no test shows it.)
- [x] `docs/features/daemon.md` says what happens when the queue cannot be saved.
- [x] Each behaviour has a test that fails on the commit before the change.

## Notes

- `docs/research/2026-12-24-pueue-faults-that-reach-qrun.md`, part 2.
- The shell lines that start a job are `shell_command` in `src/jobs.rs`. They end in `exec`, so today
  nothing of qrun is left to see the exit code.
- Ideas, none tried: the job's shell writes the exit code to a file of qrun's own, which
  also helps after a crash; after a refused add, look for the task and remove it.
- That the daemon kills the other running jobs is in pueue (`ok_or_shutdown!`). They really
  are killed, so reporting them as killed is right.

## Log

- 2026-12-24: filed from the research turn on job queues.
- 2026-12-24: plan of milestone 2: criterion on the saved log added (edge case 11 of the spec research, the same full disk).
- 2026-12-24, implementer: done. The daemon notes the results that pueue cannot save (`src/results.rs`), the
  next daemon puts them into the queue (`Left::settle` in `src/jobs.rs`), and a job that the daemon refused is
  stashed and removed (`started_though_refused` in `src/cmd.rs`). Why so, and what was not taken:
  `docs/decisions/2026-12-24-results-the-queue-file-lacks.md`.
  - The new tests with the `src/` of `main` before the change (`cargo test --test integration -- unsaved
    could_not although_it_was refused_never cannot_be_saved comes_back`, task 192): the four on a finished,
    an unknown, a refused and a started job fail (137 for 0, 137 for 125, and so on), and so does
    `a_task_that_comes_back_after_it_was_collected_keeps_its_log`: a second `wait` emptied the saved log when
    the daemon could not save that it had removed the task. That was found and repaired here.
    `a_job_that_was_refused_never_runs` stopped at the wording there, so its check of the wording was moved to
    the end. With the `src/` of `main` after that (task 210) it fails because the second try attaches to the
    refused job and does not return.
  - `a_log_or_result_that_cannot_be_saved_leaves_the_task_in_the_daemon` passes on the old code too: the
    criterion on the saved log was met already, and only the test was missing.
  - A disk that is really full, by hand: an image of 24 MB in a scratch folder, APFS and HFS+, filled with
    `dd`, and a daemon started with `qrun daemon`, because launchd refused one there. The first version
    could not create its notes and reported all as unknown. With the reserve of 64 KB: `failed (exit 7)`
    for the job that ended, `killed (exit 137)` for the one that pueue killed, and the queued one ran.
  - Not run on Linux.
  - Filed: `2026-12-24-cancel-while-queue-cannot-be-saved.md`, `2026-12-24-full-disk-empties-last-id.md`.
  - Checks, after the rebase onto 2e89e18 (`2026-12-24-notes-of-run-and-submit` landed, one conflict in `queue`):
    `scripts/q run -g heavy -- cargo test` exit 0 (task 207, 47 s; 130 integration tests), `cargo build`,
    `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check` pass.
- 2026-12-24: merged, done. The daemon reports the true result when it cannot save its queue; `docs/features/daemon.md` says what happens. After the rebase: `cargo build`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check`, `cargo run -- status` exit 0; `scripts/q run -g heavy -- cargo test` exit 0 (131 and 4 passed). Review: approve with changes, the changes are follow-ups, added to `2026-12-24-unreadable-queue-file` and `2026-12-24-cancel-while-queue-cannot-be-saved`.
