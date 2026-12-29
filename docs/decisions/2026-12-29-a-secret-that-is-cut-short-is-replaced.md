# A daemon that starts replaces a secret that is cut short, not only an empty one

| Field | Value |
|---|---|
| Date | 2026-12-29 |
| Made by | agent |
| Ticket | 2026-12-29-an-empty-secret-closes-the-queue-for-good.md |
| Status | accepted |

## Decision

- Once it holds the lifetime lock, a daemon deletes `shared_secret` if it is shorter than the 512 bytes that pueue writes,
  and has pueue's own function make a new one. Only an ordinary file of the user is deleted, never a link.
- A new one has mode 0600 from the first moment. pueue asks for 0640, so qrun sets the umask to 077 for that call, and back.
- If the write fails, what is left of the file is deleted, and the daemon ends with the reason.
- A living daemon with an empty or missing secret is named with its `kill`, as one without its socket. No command
  repairs the file under it.

## Why

- With an empty secret no command gets an answer, ever. With a short one everything works, because the daemon and the commands
  read the same file, but it is easier to guess, down to a single character. Nobody would notice.
- Under the lifetime lock no other daemon lives that still knows the old one.
- The jobs get the daemon's umask, so it must not stay at 077. No other thread runs yet at that moment.

## Alternatives considered

- Replace only an empty one: leaves the weak one in place for good.
- Write the file with code of our own, under another name first: a second place that knows how to make a secret. The next
  start repairs whatever a crash in between leaves.
- Tighten the mode of a secret that is there: its folder is closed to others already (0700), unless the user has opened it.

## Consequences

- If a later pueue makes shorter secrets, `SECRET_LEN` in `src/daemon.rs` has to follow. Until then each start would make a new
  one, which harms nothing.
- The certificate and the key of pueue can be left empty in the same way. qrun's daemon never reads them, because it listens
  on a Unix socket, so nothing is done about them.
- Updated: [daemon](../features/daemon.md).
