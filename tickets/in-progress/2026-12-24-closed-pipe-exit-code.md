---
title: Exit with the job's code when the reader of the output goes away
status: in-progress
milestone: 2. Hardened
priority: P1
area: cli
created: 2026-12-24
raised-by: agent
owner: loop-implementer
branch: 2026-12-24-closed-pipe-exit-code
rejections: 0
---

## Problem

When whatever reads qrun's output closes it early (`| head`, `| grep -q`), `run` and `wait` panic:
four lines about `stdio.rs` and "Broken pipe" on stderr, and exit 101, also for a job that passed.
`docs/goals.md` lists a wrong exit code under "Must never happen". Steps to see it, in bash:
`set -o pipefail; qrun run --tail 20000 -- seq 20000 | head -1; echo $?`.
`log --print | head -1` prints `qrun: cannot print the log: Broken pipe (os error 32)` and exits 125.

## Acceptance criteria

The behaviour is decided: `docs/architecture.md`, "Exit codes".

- [ ] `run` and `wait` whose stdout is closed early print nothing about it and exit with the job's
      code, 0 and non-zero.
- [ ] The same when stderr is closed: the note "queued task" ends neither a `run` nor a `submit`. Today
      `submit` then queues the job, prints no id and exits 101 (seen).
- [ ] `submit`, `status`, `log` and `log --print` say nothing either when their reader goes away, and
      exit 0.
- [ ] Another failure to write (a full disk) is one line on stderr. `run` and `wait` still exit with the
      job's code, the other commands with 125.
- [ ] Each behaviour has a test that fails on the commit before the change.

## Notes

- `docs/research/2026-12-24-use-it-as-an-agent.md`, part 3.
- `println!` and `eprintln!` panic when they cannot write. They are used all through `src/cmd.rs`.

## Log

- 2026-12-24: filed from the research turn on using qrun as an agent.
- 2026-12-24: criteria added from the review of `2026-12-24-submit-prints-queued-note`.
- 2026-12-24: plan of milestone 2: the open exit codes decided, two criteria on stderr joined.
