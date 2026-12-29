# The lock of the commands is the file in the cache and the daemon's directory

| Field | Value |
|---|---|
| Date | 2026-12-29 |
| Made by | agent |
| Ticket | 2026-12-27-lock-file-deleted-while-in-use.md |
| Status | to review |

## Decision

1. Whoever needs the lock of the commands (a command, or a daemon that ends itself) takes two: first `lock` in the cache, as before, and then a lock on the
   daemon's directory itself (`flock` on the directory, no new file). Nobody waits for the first while holding the second. The daemon waits for neither: it
   takes both or tries again later.
2. A command that finds no daemon's directory creates it before it locks it, with the mode it always has. So a command that ends
   with `bad config` on a new machine leaves an empty directory behind, and still starts no daemon.
3. Where the directory cannot be opened or locked, the file in the cache counts alone, as before.

## Why

- The file in the cache can be deleted while it is held or waited for, and the next command then locks a new one: a job ran twice, or two jobs
  got one id ([research](../research/2026-12-27-where-two-jobs-still-overlap.md), part 2). That neither happens is the first of our [goals](../goals.md).
- Clearing a cache does not touch the daemon's directory. If somebody deletes that one, the queue is gone with it.
- An installed 0.2.0 knows only the file in the cache, so that stays, and stays first.
- Always the same order, so two processes cannot wait for each other. That holds also when each has a file of its own in the cache, an old one and a new
  one: they meet at the directory, and whoever has that waits for no other lock.
- Point 3: what worked before goes on working, such as a queue whose directory the user may enter but not list.

## Alternatives considered

- **Look again after the lock was taken**, and open the file anew if the path names another. It helps only the command that waits, not the one that holds it.
- **Only the lock in the daemon's directory.** An older qrun and a newer one would not keep each other out.
- **A new file in the daemon's directory.** A command that may write into the files there but create none
  (`a_command_that_may_create_no_file_beside_the_queue_can_queue`) could not make it after an upgrade.
- **`daemon.lock` or `last-id`.** The daemon holds the first for as long as it lives. The second may be missing, and it is there to be written.

## Consequences

- An older qrun still has the old weakness: if the file is deleted while one is at work, it and any other command, also a newer one, can queue at once. It ends
  with the upgrade.
- A process that hangs with the lock holds up the others as before, no more and no less.
- Whoever changes the lock keeps the order, and keeps both for as long as 0.2.0 may be installed.
- Updated: [architecture](../architecture.md) ("How a job flows", "Two versions at once", "Where data lives"), [daemon](../features/daemon.md) ("Works when"),
  [submit and wait](../features/submit-wait.md) ("Works when").
