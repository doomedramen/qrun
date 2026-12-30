---
title: Say that what stands behind && is not queued, and that Python holds its output back
status: in-progress
milestone: 3. Released
priority: P2
area: docs
created: 2026-12-30
raised-by: agent
owner: loop-implementer
branch: 2026-12-30-what-stands-behind-the-command-is-not-queued
rejections: 0
blocked-by: 2026-12-29-what-the-docs-say-about-harnesses.md
---

## Problem

Two things that a stranger's agent can meet with its first jobs, and that no page names. Both seen on macOS on 2026-12-30.

**1. `&&` ends the command.** `qrun run -- cd web && ./bench.sh` queues only `cd web`. The shell runs `./bench.sh` afterwards, outside the queue, beside the jobs of
others, and qrun has said `ok (exit 0)`. To see it:

```sh
export QRUN_HOME=$(mktemp -d)
printf '#!/bin/sh\ndate +%%T; sleep 2; date +%%T\n' > bench.sh; chmod +x bench.sh
(qrun run -- cd . && ./bench.sh) & (qrun run -- cd /tmp && ./bench.sh) & wait
```

The second benchmark starts before the first has ended (seen: 23:27:47 to 49, and 23:27:48 to 50). `qrun run -- source .venv/bin/activate && ...` does the same where `sh` is bash, as on macOS. `;`, `||` and `|` are split by the
shell too. The block for agents (`src/instructions.md`) says "One script for steps that belong together", but not why.

**2. Python holds its output back** when it goes to a file, as it does in a job. So `qrun run -- timeout 2 python3 long.py`, with a script that prints ten lines a second,
ends with `qrun: no output` and `failed (exit 124)`, a `cancel` gives `no output` too, and the log of a running job is empty. In a `unittest` suite that prints a lot, the prints come
after the report, and the failure is not in the last 60 lines. With `python3 -u` or `PYTHONUNBUFFERED=1` each of these is right.

## Acceptance criteria

- [ ] The block for agents says that what stands behind `&&`, `;` or `|` is not in the job, and shows the right call (`-C DIR`, or `sh -c 'A && B'`). It gets no
      longer than needed: shorten the line about one script for it.
- [ ] The copy of the block in `README.md` is the same.
- [ ] `docs/using.md`, "How a job runs", says both things, the second with `python3 -u` and `PYTHONUNBUFFERED=1`.
- [ ] Each command in the new text was run, and its output is in the log of this ticket.

## Notes

- [Finding](../../docs/research/2026-12-30-a-first-job-in-an-ordinary-project.md), with all outputs.
- Not part of this ticket: that qrun refuses a command that is only `cd` or `export`. The finding proposes it, and the human decides.
- `blocked-by`: that branch changes `README.md` too.

## Log

- 2026-12-30: filed.
