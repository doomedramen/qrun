---
title: Refuse a job that is only `cd`, `export`, `set` or the like, and show the right form
status: open
milestone: 4. After the release
priority: P2
area: cli
created: 2026-12-31
raised-by: human
owner: unassigned
branch:
rejections: 0
---

## Problem

`qrun run -- cd web && ./bench.sh` queues only `cd web`: the shell splits the line at the `&&` before qrun sees it. qrun says `ok (exit 0)`, and the benchmark then runs outside the queue, beside the jobs of others.
That is what qrun is there to prevent. The human chose on 2026-12-31 that qrun refuses such a job in the next version
([decision](../../docs/decisions/2026-12-31-a-job-that-is-only-cd-is-refused.md)).

## Acceptance criteria

- [ ] **Which words count.** `run` and `submit` look at the first argument after the `--` that is not a `NAME=value` in front of the command (as `join` in `src/quote.rs` counts them). If it is exactly `cd`, `pushd`,
      `export`, `set`, `ulimit` or `umask`, the job is refused, whatever arguments follow, also none. So `A=1 cd web` is refused, and `umask` alone too.
- [ ] **What does not count**, and is queued as today: `/usr/bin/cd`, `'cd web'` as one argument (`command not found`, exit 127), `env cd web`, `source` and `.` (they run a file), and one of the six words further back, as in `echo cd`.
- [ ] **A chain that is typed outside the quotes.** Of `qrun run -- cd X && Y` qrun gets only `run -- cd X`, so it refuses that. Because of the 125 the shell does not start `Y`. A test runs this line in a real `sh` and shows that `Y` did not run.
      After `;` or `|` the shell starts `Y` all the same, and after `||` it starts it because of the refusal. qrun cannot prevent that, and the docs say so.
- [ ] **`-- sh -c '...'`** is never looked into: `qrun run -- sh -c 'cd X && Y'` runs both as one job, and `sh -c 'cd X'` is queued too. The same for `bash -c`.
- [ ] **The line**, one on stderr, nothing on stdout, exit 125. For `cd` and `pushd` (with the word that was given):

      `qrun: not queued: "cd" alone does nothing as a job, and what stands behind && or ; is not part of it: use -C DIR, or sh -c 'cd DIR && CMD'`

      For the other four:

      `qrun: not queued: "export" alone does nothing as a job, and what stands behind && or ; is not part of it: use sh -c 'export ... && CMD'`
- [ ] Nothing is queued and no daemon is started, also where the same command is in the queue already (of an older qrun).
- [ ] `cargo build && ./bench` cannot be seen by qrun: the warning in the README, `docs/using.md`, `docs/features/run.md` and the block for agents stays. Where they say that a `cd` alone is queued and ends `ok`, they say what happens now.
- [ ] `docs/features/run.md` ("Errors" and "Behaviour", 2) and `docs/features/submit-wait.md` describe it, and "Works when" names the tests. Each test fails without the change.
- [ ] It is a change of what a call returned in 0.2.0, so the second number of the version goes up, and `scripts/release-notes.md` says it first ([what stays the same](../../docs/using.md#what-stays-the-same)).

## Notes

- Tried on macOS on 2026-12-31 with the qrun of `main`: `cd`, `export`, `set`, `ulimit` and `umask` without arguments each end with `ok (exit 0)`; `pushd` without one ends with 1.
- `dash`, the `sh` of Debian and Ubuntu, has no `pushd` (exit 127), so a test must not expect today's `ok` on Linux.
- `ulimit -a`, `umask` and `export -p` print something, so they are refused although they do a little. `sh -c 'ulimit -a'` still shows a job's limits.
- `A=1` alone also does nothing and ends with exit 0 (`docs/features/run.md`, "Behaviour", 2). The human was not asked about it, so it stays.
- `not_queued` in `src/cmd.rs` makes the beginning of the line; a script on standard input is refused with it for the same reason
  ([decision](../../docs/decisions/2026-12-29-a-script-on-standard-input-is-refused.md)).
- The finding: `docs/research/2026-12-30-a-first-job-in-an-ordinary-project.md`, part 1.

## Log

- 2026-12-31: filed after the human's yes to question 7 of the review pack of milestone 3.
