# Only files with a name that qrun gives are deleted, and the old names are not among them

| Field | Value |
|---|---|
| Date | 2026-12-29 |
| Made by | agent |
| Ticket | 2026-12-29-pruning-deletes-files-that-qrun-did-not-write.md |
| Status | to review |

## Decision

1. In `logs/` qrun deletes, and reads as saved files, only names of the form `YYYYMMDD-HHMMSS.UUUUUUZ-ID` with `.log`, `.json`
   or `.part`. The whole name has to be what qrun would write for that time and id.
2. The names from before 2026-12-24, `YYYYMMDD-HHMMSS-ID` in local time, stay. This overturns "They are pruned after 7 days like the rest" in
   [the decision on names in UTC](2026-12-24-saved-result-names-in-utc.md).
3. What qrun finds by listing a folder it deletes only if it is a file of the user who runs it: no link and no folder. The exception
   is the folder of a daemon that has ended, in `jobs/`. It goes with what is in it, and is known by its whole name too.

## Why

- `QRUN_HOME` can be a folder that has a `logs/` already. A file deleted there is gone for good, and one that stays costs a little space.
- Nothing in an old name says that it is qrun's. A date, a time and a number is what other programs call their logs too.
- No version with the old names was released. Those files are from a few days of development, and most of them lie in `~/.cache/agentq/logs`, where
  no qrun prunes.

## Alternatives considered

- Pruning an old name if the `.json` beside it reads like a result of qrun: certain enough, but it is code for files that nobody outside this
  project has, and a `.log` without its `.json` would stay all the same.
- A mark in `logs/` that says qrun made the folder: files that others put there later would still be deleted.
- Leaving out a daemon's folder of another user as well: jobs of that daemon could still run, and the next job would start beside them. The
  daemon does not start if it cannot take such a folder over.

## Consequences

Whoever has old names in `logs/` deletes them by hand. [log](../features/log.md), "Pruning", and [architecture](../architecture.md), "Where data lives",
say what is deleted.
