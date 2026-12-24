---
title: Exit with the job's code when the reader of the output goes away
status: open
milestone: 2. Hardened
priority: P1
area: cli
created: 2026-12-24
raised-by: agent
owner: unassigned
branch:
rejections: 0
---

## Problem

When whatever reads qrun's output closes it early (`| head`, `| grep -q`), `run` and `wait` panic:
four lines about `stdio.rs` and "Broken pipe" on stderr, and exit 101, also for a job that passed.
`docs/goals.md` lists a wrong exit code under "Must never happen". Steps to see it, in bash:
`set -o pipefail; qrun run --tail 20000 -- seq 20000 | head -1; echo $?`.
`log --print | head -1` prints `qrun: cannot print the log: Broken pipe (os error 32)` and exits 125.

## Acceptance criteria

- [ ] `run` and `wait` whose stdout is closed early print nothing about it and exit with the job's
      code, 0 and non-zero.
- [ ] The same when stderr is closed: the note "queued task" must not end a `run`.
- [ ] `status`, `log` and `log --print` say nothing either when their reader goes away. Their exit
      code in that case is chosen and written in `docs/features/log.md`.
- [ ] Another failure to write (a full disk) is still reported by `log --print`.
- [ ] Each behaviour has a test that fails on the commit before the change.
- [ ] The same holds for stderr: `submit` whose stderr nobody reads any more queues the job, but exits 101 without printing the id (seen). `run` writes its note in the same way.

## Notes

- `docs/research/2026-12-24-use-it-as-an-agent.md`, part 3.
- `println!` and `eprintln!` panic when they cannot write. They are used all through `src/cmd.rs`.

## Log

- 2026-12-24: filed from the research turn on using qrun as an agent.
- 2026-12-24: criteria added from the review of `2026-12-24-submit-prints-queued-note`.
