# The daemon ends itself after 10 idle minutes, and no command ever stops one

| Field | Value |
|---|---|
| Date | 2026-12-24 |
| Made by | agent |
| Ticket | 2026-12-24-daemon-upgrade.md |
| Status | accepted; "the lock file" is two locks since 2026-12-29-commands-lock-the-daemons-directory-too.md, and the daemon takes both; the 10 minutes are 10 to 20 seconds for a daemon outside the login session of macOS since 2026-12-30-a-daemon-outside-the-login-session-ends-sooner.md |

## Decision

After an upgrade the old daemon goes on until it has nothing to do, and the next command
starts a new one.

- **The daemon ends itself** once it has held no unfinished task (queued, running, paused or
  stashed) for 10 minutes. Finished tasks that nobody collected do not keep it alive: they are
  in the queue file and still there afterwards. It takes the lock file that a command holds
  while it queues a job, looks once more, and ends as on SIGTERM with that lock still held, so
  that no job can slip in between. If the lock is taken, it tries again later.
- **What a command may do to a daemon of another version**: everything it does to its own.
  It queues, waits, reads, sets limits, and cancels the task it was asked to cancel.
- **What it may not do**: stop, signal or replace a daemon that lives, with jobs or without,
  or change files the two share in a way that the other cannot read (see
  [architecture](../architecture.md), "Two versions at once").
- **If the daemon's pueue speaks another protocol**, the command sends it nothing after the
  greeting, which holds pueue's version. One line says that a daemon of another qrun version
  runs and ends by itself 10 minutes after its last job, exit 2. The versions that a qrun
  can talk to are a list in the code; today that is only the pinned one.
- **A queue file that the daemon cannot read** is renamed, never overwritten. The daemon
  starts with an empty queue, and the command that started it prints one line on stderr that
  names the kept file.

## Why

Priority 1 in [goals](../goals.md), correctness. One daemon serves the agents of several
projects, and stopping it kills their running jobs. If no command can stop a daemon, no mistake
in comparing versions can cost a job. Priority 3, simplicity: nothing compares qrun versions,
and two binaries used in turn do not take the daemon from each other.

[The launch details](2026-12-24-launch-details.md) already say that a start never stops a
process. This keeps to that.

## Alternatives considered

- **The newer command stops an idle older daemon at once.** Quicker, but a command then ends
  a process that others use, and needs an order between versions. Builds of `main` all have
  the same version number.
- **The daemon hands its running jobs to a new one.** pueue cannot take over a running
  process.
- **Leave the old daemon until the machine restarts** (as before): a fix in the daemon never
  arrives on a machine that is not restarted.
- **Refuse to start on an unreadable queue file**: loses nothing more, but stops every agent on
  the machine until a person acts.

## Consequences

- A fix in the daemon's part takes effect only with the next daemon. On a machine that is
  never idle for 10 minutes that can take long.
- A daemon from before this change does not end itself. It goes on until it is stopped or the
  machine restarts, and newer commands use it as it is.
- A command after an idle time takes a moment longer, because it starts the daemon.
- Whoever moves the pueue pin has to check that the new version reads the old queue file.
- Updated: [daemon](../features/daemon.md), [architecture](../architecture.md).
