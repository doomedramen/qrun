---
title: On Linux, keep the output of a job that writes to /dev/stderr
status: in-progress
milestone: 2. Hardened
priority: P2
area: logs
created: 2026-12-24
raised-by: agent
owner: loop-implementer
branch: 2026-12-24-linux-dev-stderr-empties-log
rejections: 0
blocked-by: 2026-12-24-suite-passes-on-linux.md
---

## Problem

`docs/features/run.md` ("Output") says that the saved log keeps every byte. pueue gives a job its log
file as output, not a pipe. On Linux, opening `/dev/stderr` or `/dev/stdout` opens that file again from
the start, so `echo message > /dev/stderr`, common in scripts, should empty the log. What the job
prints next lands behind a hole of NUL bytes. The exit code stays right, but the output of a failed
test run before that line is lost.

This is from memory of how Linux works, not from a run. On macOS those paths work, and the same effect was provoked by a job
that writes to its log by path: 1000 lines were gone.

## Acceptance criteria

- [ ] The log says whether `qrun run -- sh -c 'seq 1000; echo oops > /dev/stderr; echo last'` loses
      output on Linux. If it does not, the ticket ends here, with a test that shows it.
- [ ] If it does: all 1002 lines are printed and saved, in order, on Linux and macOS, also with
      `> /dev/stdout` and `| tee /dev/stderr`. Or, if that costs too much, a decision record says why
      not, and `docs/features/log.md` and the README say what happens and that `>&2` is safe.
- [ ] With a fix, these are as before: the job's exit code, `cancel`, the end of a job's processes after
      a crash, and that a process which a finished job left behind does not hold up the next job.
- [ ] The behaviour has a test that runs on both systems.

## Notes

- `docs/research/2026-12-24-pueue-boundary.md`, part 2.
- A pipe between the job and its log would avoid it, but then something has to read the pipe for as long
  as any process of the job holds it. The shell lines that start a job are `shell_command` in
  `src/jobs.rs`.

## Log

- 2026-12-24: filed from the research turn on the pueue boundary.
