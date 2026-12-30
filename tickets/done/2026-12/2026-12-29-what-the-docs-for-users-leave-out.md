---
title: Say in the docs for users what a stranger trips over
status: done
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

- [x] `docs/features/daemon.md`, "The processes of a job", names `su -c` and `runuser -c` with the way out, and `docs/using.md`, "How a job runs", has it in one line.
- [x] 2 to 5 are put right in `docs/using.md`, each in a sentence. 5 may go into `docs/features/run.md` instead.
- [x] 6 is said in `docs/installing.md`, "Upgrade", in a sentence or two.
- [x] No sentence is added to the block for agents.

## Notes

- To end what `su` has started in code as well would change the decision named above, and `su` would have to be known by its name: from outside it looks like the documented `setsid -w`. Not done here; correctness is served by the way out.
- `docs/using.md` is also touched by `2026-12-29-a-script-on-standard-input-never-runs.md` and `2026-12-29-other-users-can-get-into-the-queue.md`, each in another paragraph.

## Log

- 2026-12-29: filed from the bug hunt before the first release (`docs/research/2026-12-29-bug-hunt-before-the-first-release.md`).
- 2026-12-29: 6 added by the research turn on CLI release practice.
- 2026-12-30: written, docs only: `docs/using.md`, `docs/installing.md`, `docs/features/daemon.md`. Each point was tried first with `main` of today in a `QRUN_HOME` of its own, and all six still hold.
  - 1, as root in an `ubuntu:24.04` container (debug build of `main`): `qrun submit -- su bob -c 'sh LOOP'`, a line every 0.2 s, ended with `qrun cancel` or SIGTERM to the daemon, then `qrun run -- sleep 1`. Lines during that next job: `su bob -c`,
    `su - bob -c` and `runuser bob -c` 7 or 8, one try each way; `runuser -u bob --`, `sudo -u bob` and `setpriv --reuid=bob` 0. A daemon killed with SIGKILL was not tried again.
  - 2, macOS: `qrun run -- printf '\033[31mred\033[0m\n' | cat -v` prints `^[[31mred^[[0m`. A line that is cut loses its colours, so the sentence says that too.
  - 3, both systems: with `umask 077; ulimit -n 300` the job has umask 0022 and its own limit. `sh -c 'umask 077; touch f'` makes `f` with `-rw-------` (macOS).
  - 4, macOS: `qrun run -- time -l true` is `-l: command not found`, exit 127; with `/usr/bin/time` it works.
  - 5, macOS: 7 lines of the script with `+`; none with `env -u SHELLOPTS`. None on Ubuntu, where `/bin/sh` is dash, so the sentence says "can".
  - 6, macOS: jobs queued with `main`, its daemon stopped, then the build before the last merge: both waiting jobs ran, with the right output and exit codes 4 and 0. The two addresses cannot be tried before the release; they are
    those of `scripts/install.sh` and of the README, with a version.
  - `cargo test --test docs`: 5 passed, 0.87 s. `DETACH`, the one line of `docs/using.md` that an integration test reads, is unchanged, so that suite was not run. Nothing was added to the block for agents.
- 2026-12-30: two changes from the review: `sudo -u USER CMD` is ended with the job only if qrun runs as root. The reviewer tried it as an ordinary user with passwordless sudo in `ubuntu:24.04`, where CMD goes on after a cancel; the trials above were all as
  root. `docs/using.md` and `docs/features/daemon.md` say so now. `cargo test --test docs` run again: 5 passed.
- 2026-12-30, merger: closed. Review approved. Landed: the docs for users say what a stranger trips over (`su -c` and `runuser -c`, colour, umask and limits, `time -l`, `SHELLOPTS`, the way back to an older version). Docs only.
