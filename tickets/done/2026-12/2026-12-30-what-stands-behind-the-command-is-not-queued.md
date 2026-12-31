---
title: Say that what stands behind && is not queued, and that Python holds its output back
status: done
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

- [x] The block for agents says that what stands behind `&&`, `;` or `|` is not in the job, and shows the right call (`-C DIR`, or `sh -c 'A && B'`). It gets no
      longer than needed: shorten the line about one script for it.
- [x] The copy of the block in `README.md` is the same.
- [x] `docs/using.md`, "How a job runs", says both things, the second with `python3 -u` and `PYTHONUNBUFFERED=1`.
- [x] Each command in the new text was run, and its output is in the log of this ticket.

## Notes

- [Finding](../../docs/research/2026-12-30-a-first-job-in-an-ordinary-project.md), with all outputs.
- Not part of this ticket: that qrun refuses a command that is only `cd` or `export`. The finding proposes it, and the human decides.
- `blocked-by`: that branch changes `README.md` too.

## Log

- 2026-12-30: filed.
- 2026-12-30: done. The trap stands in the README under "Run a first job", in `docs/using.md` (at `-C` and as the first point of "How a job runs"), in the block as its second
  point, and in `docs/features/run.md`. The proposal of the finding is in `docs/knowledge.md` under "Ideas", marked `PROPOSED:`; nothing of it is built.
  - The block: two lines on the trap came in, the line about one script went into them, and other points lost words: 578 words and 3,450 bytes before, 580 and 3,448 after.
  - Each form was run with a build of `main` (`0aa0ca5`) in a `QRUN_HOME` of its own, macOS. `bench.sh` prints its folder, the variable `VENV` and the time. The first four in `/bin/sh` (bash), `/bin/dash`,
    `/bin/bash` and `/bin/zsh`, with the same result in each; the fifth, sixth and seventh in `sh`, `bash` and `zsh`:

    | Command | Result |
    |---|---|
    | `qrun run -- cd web && ./bench.sh` | `qrun: no output`, `task 0 ok (exit 0)`, and after it `in dtr`: the benchmark ran outside the job, in the caller's folder |
    | `qrun run -C web -- ./bench.sh` | `in web`, inside the report of the job, `ok (exit 0)` |
    | `qrun run -- sh -c 'cd web && ./bench.sh'` | the same |
    | `qrun run -- bash -c 'source .venv/bin/activate && ./bench.sh'` | `venv=on`, `ok (exit 0)` |
    | `qrun run -- bash -c 'source .venv/bin/activate && python bench.py'`, with a real environment | `venv python: True`, `ok (exit 0)` |
    | `qrun run -- sh -c 'echo A && echo B'` | `A`, `B`, `ok (exit 0)` |
    | `qrun run --tail 1 -- timeout 2 python3 long.py` | `qrun: no output`, `failed (exit 124)` |
    | the same with `python3 -u` | `last 1 of 20 lines`, `step 19`, `failed (exit 124)` |
    | the same with `PYTHONUNBUFFERED=1` in front of `timeout` | `last 1 of 19 lines`, `step 18`, `failed (exit 124)` |

    `qrun run -- echo one ; echo two`, `... | sed` and `sh -c 'exit 3' || echo` ran the second part in the caller's shell too. The log of a running `python3 long.py` had 0 lines after 2.5 s, with `-u` 23.
  - Checks: `cargo test --test docs`, 5 passed in 0.9 s; `cargo test --test integration instructions`, 2 passed in 0.7 s; `cargo fmt --check` ok; `cargo clippy --all-targets -- -D warnings` ok in 33 s.
    The full suite was not run; that is left to the merger.
- 2026-12-31: after the review, the point on the trap says "Not `qrun run -- cd DIR && CMD`" and that the script file itself is queued, and "on this machine" is back in the point on benchmarks. The block has
  596 words and 3,525 bytes now (578 and 3,450 on `main` before this ticket).
- 2026-12-31: closed by the merger. The docs for users and the block for agents say what stands behind `&&`, where a job's environment is written, and what a Linux desktop short of memory can end. Stack checked at 1e0c3b9: macOS 539 and Linux 547 passed, 0 failed. Review: approved.
