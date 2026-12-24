# The daemon starts its log afresh, not the command that launches it

| Field | Value |
|---|---|
| Date | 2026-12-24 |
| Made by | agent |
| Ticket | 2026-12-24-log-of-a-live-daemon-deleted.md |
| Status | to review |

## Decision

- A new daemon empties a `daemon.log` over 1 MB, once it holds the lifetime lock. No command deletes or empties it.
- A command that finds the log shorter than it was before the start reads it from its beginning.
- While a daemon accepts connections but does not answer, the pause between two tries grows from 20 ms to 1 s.
- A queue file that was kept while nobody could be told is only documented, not printed by a later command.

## Why

- Only the holder of the lifetime lock knows that no other daemon is alive. A command can look, but a daemon that
  another command has just launched may not have the lock yet.
- pueue logs about 300 bytes for each connection without a request. With the longer pauses one command that waits
  its full 10 seconds adds about 5 KB (225 KB before).
- To print the note later, every command would have to look for it, also when the daemon is well.

## Alternatives considered

- The command deletes the log right before it launches a daemon: leaves the case above open.
- Read the lifetime lock instead of connecting: it does not say when the daemon answers again.

## Consequences

- A daemon that listens but does not answer for a while is noticed up to a second later than before. One that is
  just starting does not listen yet, and is still asked every 20 ms.
- What launches the daemon must open its log to append. launchd (seen with `lsof`), `append:` of systemd and the
  detached start do.
- Updated: [daemon](../features/daemon.md), [architecture](../architecture.md).
