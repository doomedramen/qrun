# On Linux, a daemon whose directory is gone is found in /proc

| Field | Value |
|---|---|
| Date | 2026-12-25 |
| Made by | agent |
| Ticket | 2026-12-24-linux-second-daemon-beside-a-lost-one.md |
| Status | to review |

## Decision

Before a command on Linux starts a daemon, with systemd or without, it looks through `/proc` for one that still runs
for the same directory. If there is one, it starts none, waits for its end, and after 10 seconds names the process, exit 2, as on macOS.
A process is that daemon if all of this holds:

- It belongs to the same user.
- Its command line is a program with the name `qrun` or one that begins with `qrun-`, and the one argument `daemon`.
- Its `QRUN_HOME`, or without one its `HOME`, leads to the directory of this command. Nothing else is taken from its
  environment.
- At that path it sees the same folder as this command (`/proc/PID/root`, device and inode).

## Why

- Correctness, priority 1 in [goals](../goals.md): never two daemons for one queue, because their jobs overlap.
- A false alarm stops all work, so each condition has to exclude something: another user, another program with a `daemon`
  command and the same `HOME`, another `QRUN_HOME`, and a container with another folder at the same path, whose
  processes the host sees.
- It finds the daemons of all older versions, which a mark made by new ones would not. So it helps at once
  after an upgrade.
- One way serves both cases, with systemd and without.
- A daemon that is just ending is waited for like any other, and the next one starts as soon as it has ended.

## Alternatives considered

- **A name for the systemd unit, made from the directory**: nothing without systemd, nor for a daemon of an older version. A unit that
  is just ending, or that failed, would be in the way.
- **The open `daemon.lock` in `/proc/PID/fd`**: its path tells of a deleted directory, but not of one that was moved. As one more
  condition it excludes nothing that is left.
- **Whether that lock is held**: a deleted file cannot be opened again on every file system (tried: a Mac folder in a container of OrbStack).
- **A file outside the directory that names the process**: it can be deleted too, and older versions do not write it.
- **Only document the difference**: a deleted state folder is an ordinary accident, and the overlap is silent.

## Consequences

- After the directory of a running daemon was deleted or moved, or the files in it were deleted, qrun does not work until that
  process is ended by hand. The message names it, says that its files may be gone, and gives the `kill` that ends it.
- A daemon that has not taken its lock after 10 seconds, on a very slow machine, looks the same. So the message says that as
  well, and to try again before the `kill`: for the slow one that is enough, and beside a lost one it does no harm.
- Not found, so that a second daemon starts: a daemon that the command cannot see (another container or sandbox with process ids of
  its own) or whose `/proc` entry it may not read (a sandbox with a user namespace of its own, a daemon with more
  privileges), and a program renamed to something other than `qrun` or `qrun-...`.
- Two containers that share the folder and see each other's processes count as one place: there it is the lost daemon.
- `qrun daemon` by hand does not look. Only the tests do that.
- The command line and the two variables must keep their meaning in later versions.
- Tried on Ubuntu 24.04 with systemd 255 and without, and in containers that share process ids.
- Updated: [daemon](../features/daemon.md), [architecture](../architecture.md).
