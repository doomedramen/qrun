---
title: On Linux, keep the output of a job that writes to /dev/stderr
status: done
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

- [x] The log says whether `qrun run -- sh -c 'seq 1000; echo oops > /dev/stderr; echo last'` loses
      output on Linux. If it does not, the ticket ends here, with a test that shows it.
- [x] If it does: all 1002 lines are printed and saved, in order, on Linux and macOS, also with
      `> /dev/stdout` and `| tee /dev/stderr`. Or, if that costs too much, a decision record says why
      not, and `docs/features/log.md` and the README say what happens and that `>&2` is safe.
- [x] With a fix, these are as before: the job's exit code, `cancel`, the end of a job's processes after
      a crash, and that a process which a finished job left behind does not hold up the next job.
- [x] The behaviour has a test that runs on both systems.

## Notes

- `docs/research/2026-12-24-pueue-boundary.md`, part 2.
- A pipe between the job and its log would avoid it, but then something has to read the pipe for as long
  as any process of the job holds it. The shell lines that start a job are `shell_command` in
  `src/jobs.rs`.

## Log

- 2026-12-24: filed from the research turn on the pueue boundary.
- 2026-12-24: tried on Ubuntu 24.04 (arm64, own `QRUN_HOME`). The output is lost:
  `qrun run -- sh -c 'seq 1000; echo oops > /dev/stderr; echo last'` exits 0, and the saved log has 3898 bytes:
  `oops`, 3888 NUL bytes, `last`. The same with `> /dev/stdout` and `| tee /dev/stderr`, in `dash` and `bash`.
  With `>&2` all 1002 lines are there. `>> /dev/stderr` loses the message itself.
- 2026-12-24: no fix, decided as agent in
  `docs/decisions/2026-12-24-a-job-can-empty-its-own-log-on-linux.md`. A pipe read to its end kept the job from
  ending while a detached process lived (3009 ms against 0), and a pipe whose reader ends with the job killed
  that process. Append mode still lost the 1000 lines. So criterion 2 is met by its second half, and for
  criterion 3 nothing changed: no code under `src/` was touched.
- 2026-12-24: changed `docs/features/log.md`, `docs/features/run.md`, the README, and added the test
  `only_linux_lets_a_job_empty_its_own_log`. Evidence, on top of `main` at 473f4a9:
  `scripts/q run -g heavy -- cargo test`: exit 0, 122 and 4 passed (macOS, task 196); the same on Linux:
  exit 0, 116 and 4 passed (task 197). `cargo build`, `cargo clippy --all-targets -- -D warnings` and
  `cargo fmt --check` pass. An earlier macOS run (task 193) was killed after 1.3 s when the app stopped.
- 2026-12-24 (merger): closed. The docs and the README say that a job on Linux can empty its own log, and a
  test holds both systems to it; no code under `src/` changed. Review: approve with changes, the changes filed
  as follow-ups. On the rebased branch, `cargo build`, `cargo clippy --all-targets -- -D warnings`,
  `cargo fmt --check`, `cargo run -- status` and `scripts/q run -g heavy -- cargo test` (125 integration and
  4 `q` tests among them) exit 0.
