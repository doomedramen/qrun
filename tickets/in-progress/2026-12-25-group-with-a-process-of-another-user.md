---
title: On macOS, end the rest of a finished job also if a process of another user is among it
status: in-progress
milestone: 2. Hardened
priority: P2
area: daemon
created: 2026-12-25
raised-by: agent
owner: loop-implementer
branch: 2026-12-25-group-with-a-process-of-another-user
rejections: 0
---

## Problem

What a finished job leaves running is ended with it (`docs/features/daemon.md`, "What a job leaves running"). On macOS, if
one process of its group runs as another user, such as `sudo CMD &`, nothing of the group is ended: also not the job's
other processes, which run on beside the next job. The daemon stands still for 3 seconds, too.

The reason: `platform::process` in `src/jobs.rs` cannot read the start of a process of another user, so `whose` says
`Unknown`, and then no signal is sent. That is the rule for a job after a crash, and it is there on purpose
(`docs/decisions/2026-12-24-setuid-programs-and-the-kept-queue-file.md`). On Linux the start can be read, and only the
other user's process stays (seen in a container with a program that is setuid root).

`tree::look` does read the start of such a process, by `sysctl`. It is not clear that this is enough to confirm it.

## Acceptance criteria

- [ ] A decision says whether a process of another user can be confirmed as the job's on macOS, and by what.
- [ ] If it can: the job's own processes in such a group are ended, when the job finishes and after a crash, and what
      cannot be ended is named as before. A unit test shows it without another user.
- [ ] If it cannot, the reason is in the decision, and `docs/features/daemon.md` stays as it is.
- [ ] The 3 seconds are a limit for all jobs that end together, as in `end_finished`, or `docs/features/daemon.md` says
      that they count per job.
- [ ] `end_rest` in `src/tree.rs` leaves nothing of the job's own group stopped when something else ends the first process
      while what is outside the group is being ended: what was already found of the group is ended all the same. A test.
- [ ] The comment on `signal_group` in `src/tree.rs` no longer says that the job's first process always ends last.
- [ ] After a crash one job whose process hangs while it ends does not use up the time of the others (`Left::settle` in
      `src/jobs.rs`): each gets a share, as in `end_finished`. A test. "Holds nothing up" in `docs/features/daemon.md` and
      "also after a crash" in `docs/decisions/2026-12-26-a-process-that-is-ending-is-waited-for.md` are then true.
- [ ] `platform::group` does not take a group for empty because a process forked and ended between the list of numbers and the
      look at each: if a listed process is gone, it lists again, within the time limit. A test, or the reason why there is none.

## Notes

- `docs/decisions/2026-12-25-a-finished-job-is-cleaned-up-as-pueue-notes-its-end.md`.

## Log

- 2026-12-25: filed from `2026-12-24-end-what-a-finished-job-leaves.md`.
- 2026-12-25 (merger): criterion added from the review of `2026-12-24-end-what-a-finished-job-leaves`: three jobs with a leftover
  that could not be ended blocked the daemon for about 9 s (`status` took 8.5 s, the three `run` calls returned after 10.6 s).
  The 3 s also count in the job's "ran" time.
- 2026-12-25 (orchestrator): took in two follow-ups from the review of `2026-12-25-macos-ends-a-stopped-job-early`. The first
  is very rare: the second look with `is_job` finds the job gone, `end_rest` returns `Ok(None)`, and the rest stays stopped
  (shown with a unit probe). By reading, the daemon of this version cleans up through `end_left`; an older one does not.
- 2026-12-26 (orchestrator): the last two criteria come from the review of
  `2026-12-25-two-tests-fail-now-and-then-on-macos`. The first was shown at the level of `end()` (5 of 5 rounds: no job starts,
  exit 2, a second try works). The second is by reading only, never seen.
