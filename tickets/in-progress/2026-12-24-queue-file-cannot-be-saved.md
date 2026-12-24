---
title: Report the true result when the daemon cannot save its queue
status: in-progress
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

- [ ] A job that ended with exit 0, or with a code of its own, while the queue could not be
      saved is never reported as killed. Either its own code is reported, or one line says
      that the result is not known, exit 125.
- [ ] When `run` or `submit` says that the job was not queued, the job does not run.
- [ ] Once the file can be written again, the next command works with no repair by hand, and
      jobs that were queued are still there.
- [ ] When the log or the result of a finished job cannot be saved, `run` and `wait` say so in one line,
      exit 125, and the task stays in the daemon: a `wait` after the disk has room again gives the job's
      own result. (`finalize` in `src/cmd.rs` seems to do this; no test shows it.)
- [ ] `docs/features/daemon.md` says what happens when the queue cannot be saved.
- [ ] Each behaviour has a test that fails on the commit before the change.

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
