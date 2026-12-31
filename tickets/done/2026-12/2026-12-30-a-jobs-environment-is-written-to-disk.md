---
title: Tell users that the environment of a job, tokens included, is written to disk
status: done
milestone: 3. Released
priority: P2
area: docs
created: 2026-12-30
raised-by: agent
owner: loop-implementer
branch: 2026-12-30-what-stands-behind-the-command-is-not-queued
rejections: 0
---

## Problem

A job gets the whole environment of its caller, and the daemon saves that with the queue in `daemon/state.json` (`~/.local/state/qrun/daemon/state.json`, or below `QRUN_HOME`). Who exports a token in the shell has it in that file:

```
export QRUN_HOME=$(mktemp -d)
MYSECRET=hunter2 qrun submit -- true
grep -rl hunter2 $QRUN_HOME        # .../daemon/state.json
```

It stays until the result is read (`qrun wait ID`; after that it was in no file) or for 7 days, also when the daemon has ended. In a queue file that was set aside as `state.json.unreadable-...` it stays for ever, because that is never
deleted. The daemon's folder has mode 0700, so other users cannot read it, but root, backups and tools that copy the home folder can. Seen on macOS and Linux on 2026-12-30
([finding](../../docs/research/2026-12-30-what-the-daemon-holds-for-everybody.md), part 2).

The daemon needs the variables to start the job later, so this is no fault of the code. But no page for users says it, and a stranger should learn it from us. `docs/features/log.md` names secrets only for the logs.

## Acceptance criteria

- [x] `docs/using.md`, "How a job runs" or "Logs and results", says in a sentence or two: where the environment is saved, until when, who can read it, and that the logs hold the command line and the output but not the environment.
- [x] `docs/features/daemon.md` says it for `state.json` and for `state.json.unreadable-*`, and says that the latter can be deleted by hand once nobody needs it.
- [x] Nothing is added to the block for agents.

## Notes

- `2026-12-29-what-the-docs-for-users-leave-out.md` changes another part of `docs/using.md`; work this one after it.

## Log

- 2026-12-30: filed by the research turn on the pueue boundary.
- 2026-12-30: done. `docs/using.md` has a part "Secrets" under "Logs and results", linked from "How a job runs"; `docs/features/daemon.md` says it under "Jobs" and at the kept queue file.
  Nothing was added to the block for this.
  - Without `QRUN_HOME` the file is `~/.local/state/qrun/state.json`, not `.../qrun/daemon/state.json` as "Problem" says; only a `QRUN_HOME` has the folder `daemon/`.
  - New beside the finding: the command line of each started job is also in `daemon.log` (`Started task: ...`), which is not pruned. So `qrun run -- TOKEN=... CMD` is worse than an exported variable.
  - Tried on macOS with a build of `main` (`0aa0ca5`), a `QRUN_HOME` of its own and made-up values, by `grep -l` over all files below it:

    | Case | Files with the value |
    |---|---|
    | exported, `qrun submit -- true`, ended and not read | `daemon/state.json` (0644, in a folder with 0700) |
    | after `qrun wait ID` | none |
    | `qrun run`, while the job runs / after its end | `daemon/state.json` / none |
    | queued, then cancelled | `daemon/state.json`, then none |
    | `env -u TOKEN qrun submit -- ...`, not read | none; the job saw an empty variable |
    | `qrun run -- sh -c 'TOKEN=$(cat FILE) ./CMD'`, from `sh`, `bash` and `zsh` | none; the job had the 15 characters |
    | the same in double quotes | `logs/...-15.json`, `daemon/daemon.log` |
    | `qrun run -- TOKEN=value true` | `logs/...-36.json`, `daemon/daemon.log` |
    | not read, daemon ended | `daemon/state.json` |
    | then one word in the file changed by hand, and `qrun run -- true` | `daemon/state.json.unreadable-...` (0644) |
    | that file deleted, and `qrun run -- echo works` | none; the job ran, `ok` |

    That an unread result goes after 7 days was read in `prune_tasks` (`src/cmd.rs`), not tried.
- 2026-12-31: after the review:
  - Cancelling a running job removes its variables at once too: `made-up-value-9` was in `daemon/state.json` while `sleep 30` ran, and in no file after `qrun cancel ID`, without a `wait`. Both docs say so.
  - The form for a job that fetches its token is `qrun run -- sh -c 'export TOKEN="$(cat FILE)"; CMD'`. From `sh`, `dash`, `bash` and `zsh`: a script saw 15 characters, `echo "${#TOKEN}"` in the command itself too, and
    the value was in no file below `QRUN_HOME`. The old form gave `[]` for a `$TOKEN` in the command.
- 2026-12-31: closed by the merger. The docs for users and the block for agents say what stands behind `&&`, where a job's environment is written, and what a Linux desktop short of memory can end. Stack checked at 1e0c3b9: macOS 539 and Linux 547 passed, 0 failed. Review: approved.
