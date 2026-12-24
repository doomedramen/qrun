# Without `QRUN_HOME`, the user names the queue, not `HOME`

| Field | Value |
|---|---|
| Date | 2026-12-24 |
| Made by | agent |
| Ticket | 2026-12-24-another-home-is-another-queue.md |
| Status | to review |

## Decision

- qrun takes the home folder of its queue from the user database (`getpwuid` of the real user id). This goes
  for the daemon's files, the lock, the saved logs and results, and the config file.
- `HOME` counts only where the database gives no folder: no entry, a lookup that fails, a path that is not
  absolute, or a folder that does not exist. A folder that is there but may not be read or written still counts.
- `QRUN_HOME` and `QRUN_CONFIG` work as before. `QRUN_HOME` is the way to a queue of one's own.
- The daemon gets the same folder as its `HOME`. A job keeps the `HOME` of the command that queued it.
- `~` in the table of `status` stays the caller's `HOME`, because the caller's shell reads it that way.

## Why

Priority 1 in [goals](../goals.md), correctness: jobs in one group never overlap beyond its limit. Two
commands with different `HOME`s had two daemons, each with a `heavy` of its own, and nothing said so
([finding](../research/2026-12-24-what-names-the-queue.md)).

- The lock and the results go with the daemon: the lock keeps its commands apart, and `wait` and `log` look
  there for the tasks it had.
- The config goes with it too. Each `run` sets the limit of its group from the file ("the config wins"), so a
  command with another `HOME` would set a limit of 2 back to 1, or raise one of 1.

## Alternatives considered

- Go on by `HOME` and print a note where the two differ: the jobs overlap all the same.
- Fall back to `HOME` where the user's folder cannot be written to: a sandbox that opens only its own `HOME`
  would silently get a second queue again. It gets one line and exit 2, and can set `QRUN_HOME`.
- An entry whose folder does not exist as an error: users like `nobody` have `/nonexistent`, and qrun
  worked for them with a `HOME`. The folder is missing for every command alike, so they still agree.
- Only the daemon's files by the user, the config and the logs by `HOME`: see "Why".

## Consequences

- Where `HOME` is the folder in the user database, nothing changes: same folder, same launchd label, same queue.
- Whoever set `HOME` to keep a trial apart now lands in the real queue, and has to set `QRUN_HOME`.
- A queue that lived under another `HOME` is not moved. Its daemon finishes the jobs it holds, a `run` or
  `wait` of the old qrun that waits there still reports, and the daemon ends once it has been idle for 10
  minutes. The new qrun does not see it: `status`, `wait ID`, `log ID` and `cancel ID` do not find its tasks, and
  a job queued there can overlap with one in the real queue until it is done. Its logs stay in
  `.cache/qrun/logs/` under that `HOME`, where nothing prunes them any more. If its daemon was
  stopped with jobs in the queue, only an older qrun with that `HOME` starts them again.
- An older qrun beside a new one still goes by `HOME`, so with another `HOME` it still has its own queue.
- Two users have two queues, as before. That now holds for `sudo` too where it keeps `HOME`: root has a
  queue of its own, and leaves no files of root in the user's folder. (Concluded, not tried.)
- A macOS sandbox can hide the user database (tried: `sandbox-exec` without `mach-lookup` finds no entry).
  qrun then goes by `HOME`, which for most callers is the same folder.
- Updated: [daemon](../features/daemon.md), [groups](../features/groups.md),
  [architecture](../architecture.md), the README.
