---
title: Do not report ok for a script that was given on standard input and never ran
status: in-progress
milestone: 3. Released
priority: P1
area: cli
created: 2026-12-29
raised-by: agent
owner: loop-implementer
branch: 2026-12-29-a-script-on-standard-input-never-runs
rejections: 0
---

## Problem

An agent hands over a script as it does everywhere else, and gets a success for work that was never done:

```
$ qrun run -- bash -s <<'E'
echo tests ran; exit 1
E
qrun: queued task 0 in group heavy
qrun: no output
qrun: task 0 ok (exit 0), waited 0.3s, ran 0.3s, log ...
```

Shown with `bash -s` and `python3 -`, each time. The same is to be expected of `psql < file.sql` or `patch < file`. A job's input is empty by design (`exec /bin/sh -c "$1" </dev/null` in `shell_command`,
`src/jobs.rs`), and `docs/features/run.md` and `docs/using.md` say so. But nothing says it where it happens, and the block for agents does not either. `queue` in `src/cmd.rs` never looks at its own input.

P1: exit 0 for a script that would have failed is what `docs/goals.md`, "Must never happen", is there to prevent, and a here-document is an ordinary thing for an agent.

## The choice

| Option | For | Against |
|---|---|---|
| a note on stderr | breaks no call | `qrun run -- bash -s <<E && deploy` still deploys; a line for each round of a loop |
| **refuse, exit 125, nothing queued** | no wrong success; the line says the cure | also refuses calls where the input was meant for somebody else, see below |
| pass the input on | works as elsewhere | an open pipe without an end, as harnesses give, would hang the job; it eats the rest of a loop's list; the dedupe would have to compare input; a feature |

Chosen: **refuse**, by priority 1 (correctness) in `docs/goals.md`. It can still become "pass it on" in a later version; a call that works today could not become an error later as easily.

What it costs, to be written into the decision: today `while read f; do qrun run -- test "$f"; done < list` works (tried), and so do a git `pre-push` hook, which gets a list on its input, and a script that is itself piped into a shell.
They will be refused until the call has `</dev/null`, so the line has to name that cure.

## Acceptance criteria

- [ ] `run` and `submit` whose standard input is a regular file with something left to read, or a pipe or socket that holds data, queue nothing and end with 125 and one line. It says that a job gets no input, that a
      script goes into a file, and that `</dev/null` is the way if the input was not meant for the job.
- [ ] A terminal, `/dev/null`, a closed input, an empty file and an open pipe without data are as before. An open pipe holds up a command by at most 0.1 s, and qrun takes nothing from the input.
- [ ] It is checked before the lock is taken and before a daemon is started.
- [ ] A pipe whose writer is slower than the look is not noticed. The docs say so.
- [ ] Tests for a here-document, a file, a pipe with data, and an open pipe without data.
- [ ] `docs/features/run.md`, `docs/features/submit-wait.md` and `docs/using.md` say it, the block for agents (README and `qrun instructions`) in at most one line, and a decision record (made by agent, to review) has the table above.

## Notes

- `FIONREAD` or `poll` tell whether a pipe holds data. For a file, compare its size with the present offset.
- Touches `queue` in `src/cmd.rs`, as `2026-12-29-error-lines-that-do-not-name-the-cure.md` does.

## Log

- 2026-12-29: filed from the bug hunt before the first release (`docs/research/2026-12-29-bug-hunt-before-the-first-release.md`).
