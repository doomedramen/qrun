---
title: Say in the docs for users what a stranger trips over
status: in-progress
milestone: 3. Released
priority: P2
area: docs
created: 2026-12-29
raised-by: agent
owner: loop-implementer
branch: 2026-12-29-what-the-docs-for-users-leave-out
rejections: 0
---

## Problem

Small things that a stranger meets and that no page for users says, or says wrongly:

1. **`su USER -c CMD` and `runuser USER -c CMD` in a job survive a cancel.** They give CMD a session of its own, which counts as detached on purpose (`docs/decisions/2026-12-24-which-processes-belong-to-a-job.md`). As root in a container, a usual place for them, `qrun cancel` says
   `cancelled`, the next job starts, and CMD works on beside it: `cancel` 3 of 3, the daemon stopped or killed 4 of 4. A job that ends by itself is no problem. Not affected: `runuser -u USER -- CMD`, `sudo -u USER CMD`, `setpriv --reuid=USER CMD`.
2. `docs/using.md`: "There is no colour unless stdout is a terminal" holds only for qrun's own lines. The colours in a job's output are printed.
3. `docs/using.md`, "How a job runs", leaves out the umask and the limits. With `umask 077`, files that a job makes can still be read by others. `docs/features/run.md` has the way out, `sh -c 'umask 077; CMD'`, but users do not read that.
4. `qrun run -- time -l CMD` is `command not found` on macOS, since `time` is a word of the shell there. `/usr/bin/time -l CMD` works.
5. An exported `SHELLOPTS` with `xtrace` puts lines of qrun's own script into the output of a job.
6. `docs/installing.md`, "Upgrade", has only the way up. The way back works too, with jobs waiting (tried with two builds in `docs/research/2026-12-29-what-binds-us-after-the-release.md`, part 5):
   `curl -LsSf https://github.com/doomedramen/qrun/releases/download/vVERSION/install.sh | sh`, or `cargo install --locked qrun@VERSION`.

## Acceptance criteria

- [ ] `docs/features/daemon.md`, "The processes of a job", names `su -c` and `runuser -c` with the way out, and `docs/using.md`, "How a job runs", has it in one line.
- [ ] 2 to 5 are put right in `docs/using.md`, each in a sentence. 5 may go into `docs/features/run.md` instead.
- [ ] 6 is said in `docs/installing.md`, "Upgrade", in a sentence or two.
- [ ] No sentence is added to the block for agents.

## Notes

- To end what `su` has started in code as well would change the decision named above, and `su` would have to be known by its name: from outside it looks like the documented `setsid -w`. Not done here; correctness is served by the way out.
- `docs/using.md` is also touched by `2026-12-29-a-script-on-standard-input-never-runs.md` and `2026-12-29-other-users-can-get-into-the-queue.md`, each in another paragraph.

## Log

- 2026-12-29: filed from the bug hunt before the first release (`docs/research/2026-12-29-bug-hunt-before-the-first-release.md`).
- 2026-12-29: 6 added by the research turn on CLI release practice.
