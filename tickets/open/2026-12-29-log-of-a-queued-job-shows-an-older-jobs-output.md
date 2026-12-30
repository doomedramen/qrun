---
title: Print no output of an older job for a job that is still queued
status: open
milestone: 4. After the release
priority: P3
area: logs
created: 2026-12-29
raised-by: agent
owner: unassigned
branch:
rejections: 0
---

## Problem

After a queue file that could not be read was set aside, pueue counts its tasks from 0 again, and the old `task_logs/N.log` are still there. Until a new job starts, `log` takes the old file for its own:

```
qrun: task 11 is still queued
SECRET-OF-OLD
```

1 of 1: `submit -g x -- sh -c 'echo SECRET-OF-OLD; sleep 300'`; stop the daemon; write garbage into `daemon/state.json`; `submit` a new job that has to wait; `log NEW --print`. `docs/features/log.md` says that the log of a queued task is empty. By reading, `run` and `wait` are
not affected: pueue empties the file when the job starts.

## Acceptance criteria

- [ ] `log` of a task that has not started is empty, whatever lies in `task_logs/`. A test fails without the change.
- [ ] The old files stay, as evidence.

## Notes

- `Client::output` opens the file by pueue's id; `log` in `src/cmd.rs` can take none for a task without a start. `save_output`, which it calls, is changed by `2026-12-29-a-full-disk-hides-the-result-of-a-job.md`.

## Log

- 2026-12-29: filed from the bug hunt before the first release (`docs/research/2026-12-29-bug-hunt-before-the-first-release.md`).
