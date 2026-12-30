---
title: Tell users that the environment of a job, tokens included, is written to disk
status: in-progress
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

- [ ] `docs/using.md`, "How a job runs" or "Logs and results", says in a sentence or two: where the environment is saved, until when, who can read it, and that the logs hold the command line and the output but not the environment.
- [ ] `docs/features/daemon.md` says it for `state.json` and for `state.json.unreadable-*`, and says that the latter can be deleted by hand once nobody needs it.
- [ ] Nothing is added to the block for agents.

## Notes

- `2026-12-29-what-the-docs-for-users-leave-out.md` changes another part of `docs/using.md`; work this one after it.

## Log

- 2026-12-30: filed by the research turn on the pueue boundary.
