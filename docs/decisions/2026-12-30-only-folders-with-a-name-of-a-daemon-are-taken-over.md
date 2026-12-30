# A new daemon takes over only folders in `jobs/` that have a name of a daemon

| Field | Value |
|---|---|
| Date | 2026-12-30 |
| Made by | agent |
| Ticket | 2026-12-29-foreign-folders-in-the-daemons-jobs-are-deleted.md |
| Status | to review |

## Decision

1. A folder in `jobs/` is that of a daemon if its whole name is one that a qrun gives or gave: `BOOT.FAMILY.PID` or `BOOT.FAMILY.SPACE.PID`, also with
   `.ended`. `BOOT` is a UUID, on Linux with a number after it, or `unknown`; the first qrun could leave the UUID out there (`-0`). `SPACE` is a
   UUID and a number. The rest are numbers, and `FAMILY` can be `unknown` too.
2. A new daemon ends the jobs of those and deletes them. `cancel` looks for a running job only there. Every other folder, and every link, stays as it is, without a word.
3. The form stands in one place, `DirName` in `src/jobs.rs`, which writes it and reads it.

This overturns the exception in point 3 of [the decision on files with a name of qrun](2026-12-29-only-files-with-a-name-of-qrun-are-deleted.md).

## Why

- `QRUN_HOME` can be a project that has a `daemon/jobs/` of its own. What is deleted there is gone for good.
- The exception was there because a daemon that does not know the folder of the one before leaves its jobs running and starts its own beside them. That
  came from a form that stood in two places. Now a test reads back every name that a daemon can give, and has those of earlier versions written out.

## Alternatives considered

- A mark in the folder that says qrun made it: the folders of earlier versions have none, and a daemon that dies before it writes the mark leaves one without it.
- By the owner of the folder: the jobs of another user's daemon could still run, and the files of the project belong to the same user.
- A line on stderr for each foreign folder: it would come with every start, and nothing is wrong.

## Consequences

- The names are shared between versions ([architecture](../architecture.md), "Two versions at once"): whoever changes them keeps the old forms readable.
  A daemon of a version before the change would not know the new form, so after a step back to it, the jobs of a newer daemon that was killed would go on.
- The mark of a boot that is not a UUID counts as not known. macOS and Linux always give a UUID.
- Updated: [architecture](../architecture.md), "Where data lives".
