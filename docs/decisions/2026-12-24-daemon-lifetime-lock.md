# The daemon holds a lock for as long as it lives, and any command resumes paused groups

| Field | Value |
|---|---|
| Date | 2026-12-24 |
| Made by | agent |
| Ticket | 2026-12-24-built-in-daemon.md |
| Status | to review |

## Decision

- `qrun daemon` takes an exclusive lock on `daemon.lock` in its directory before it touches
  anything else there, and keeps it until its process ends. If it does not get the lock
  within 5 seconds it gives up. This comes on top of the lock file that a command holds
  while it starts the daemon.
- Once it has that lock it deletes a leftover `pueue.pid`.
- Every command that needs the queue resumes every paused group it finds, not only the
  command that started the daemon.
- A step that fails because the daemon went away is repeated on a new daemon.

## Why

Priority 1 in [goals](../goals.md), correctness: never two daemons on one queue, no job
that waits for ever.

- pueue does not keep itself single
  ([proof](../research/2026-12-24-built-in-daemon-proof.md)). The lock of the starting
  command does not cover a daemon that is just stopping: it removes its socket and its pid
  file shortly before it ends. It does not cover one started by hand or by launchd either.
- With the lock held no other daemon can be alive, so a `pueue.pid` that is still there is
  stale. pueue would refuse to start if any process has that id by now.
- If the command that started the daemon is killed before it has resumed the groups, or the
  daemon was started some other way, nobody else would resume them. qrun has no way to
  pause a group, so none is paused on purpose.
- A daemon that got SIGTERM answers for a moment longer. In a stress run 28 of 480 commands
  that came in such moments failed; with the repeat, none did.

## Alternatives considered

- Only the starting command's lock: leaves the gaps above.
- `pueue.pid` as the guard: it can name a dead or a foreign process.

## Consequences

- Somebody who pauses a group by pointing pueue at qrun's private daemon finds it resumed
  by the next qrun command.
- The lock is not passed on to jobs today. The ticket
  `2026-12-24-daemon-crash-overlap.md` can use it for that, and has one place
  (`ensure` in `src/daemon.rs`) where groups are resumed.
- Updated: [daemon](../features/daemon.md), [architecture](../architecture.md).
