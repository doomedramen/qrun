# A detached daemon starts below a process that ends as soon as the daemon answers

| Field | Value |
|---|---|
| Date | 2026-12-25 |
| Made by | agent |
| Ticket | 2026-12-25-daemon-dies-with-the-run-that-started-it.md |
| Status | to review |

## Decision

Where neither launchd nor systemd starts the daemon, the command starts `qrun detach-daemon`, which `--help` does not
list, and that starts `qrun daemon` in a session of its own. This parent waits for the daemon and prints how it ended.
Before the command goes on, it ends the parent, and the daemon belongs to the system's first process.
If the command ends first, its end of a pipe closes, and the parent ends by itself.

## Why

- Correctness, priority 1 in [goals](../goals.md): some agent harnesses end a command with all its descendants, and the
  daemon was one of them, with every job of every agent below it.
- Only the parent of a process learns how it ended. The daemon mostly logs why, but not when it is killed or cannot
  write its log. The message for that stays the same: `it ended at once (exit status: 125)`.
- While the daemon starts, it is still a descendant. A harness that stops the command then ends the daemon too. No
  job is lost: the command holds the lock until the parent has ended, so nobody can queue, and what a dead daemon left
  in the queue starts only after that. The next command starts the daemon again.

## Alternatives considered

- **Two forks, with a process between that ends at once**: the daemon is never a descendant for more than an instant, but
  nobody learns how it ended.
- **Three forks**, so that a process outside the tree watches the daemon: the system's first process has to collect the
  watcher, and in many containers it does not. Each start would leave a zombie.
- **A fork that does not run a program**: it keeps every open file of the command, so also the lock and the pipes of
  the caller, and may use only the few system calls that are safe after a fork.
- **A parent that stays**: one more process for as long as the daemon lives.

## Consequences

- A start takes about 7 ms longer (debug build, Linux).
- When qrun is itself the first process of a container, the daemon becomes its child again. It then collects the
  daemon, so that no zombie stays.
- In a container whose first process collects nothing, a daemon that has ended stays a zombie, as before. That holds
  nothing up: whether a daemon lives is known from its lock, not from its process id.
- Updated: [daemon](../features/daemon.md), [architecture](../architecture.md).
