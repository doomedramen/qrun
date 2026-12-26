# qrun blames a sandbox only where the owner and mode of the file do not explain the error

| Field | Value |
|---|---|
| Date | 2026-12-24 |
| Made by | agent |
| Ticket | 2026-12-24-say-when-a-sandbox-blocks-qrun.md |
| Status | to review; in the first point, that every command ends at once is overturned by 2026-12-25-no-daemon-where-the-sandbox-kills-it.md (`wait` and `log` still answer for a job that was collected, from its saved files, unless it is saved as `cancelled`) |

## Decision

- A permission error (`EPERM`, `EACCES`) on the daemon's socket or its secret ends the command at once, exit 2.
  No daemon is started, whatever the cause.
- The line names a sandbox where one is the cause:
  - macOS: the error is `EPERM` and the system says that this process is in a sandbox (`sandbox_check`).
  - Linux: access(2), which goes by owner, mode and attributes, does not give the same error for the file, or for
    the nearest folder that exists.
- Otherwise the line has the system's reason and does not mention a sandbox.
- A read-only file system (`EROFS`) on Linux gets the reason and "if this command runs in a sandbox, ...".
  If the socket is blocked too, a sandbox is certain, and the line says so.
- Every such line says "do not run the job without qrun".
- `run` and `submit` ask before they queue whether they may write to the folders for the number and the log.

## Why

- An agent does what the line says. Blaming a sandbox for a folder that belongs to somebody else sends it, or the
  user, to change a setting that does not help.
- An agent that reads only "blocked" may run the job directly, and then it overlaps with others: priority 1 in
  [goals](../goals.md).

## Alternatives considered

- Go by the error code alone, as the ticket says: `EACCES` is also what a folder of somebody else gives, and on macOS
  `EPERM` is what a file gives that is locked in the Finder.
- Go by the variables that the harnesses set (`SANDBOX_RUNTIME`, `CODEX_SANDBOX`): a job inherits them and runs
  outside the sandbox.
- Call every read-only file system a sandbox: containers have them too.

## Consequences

- `sandbox_check` is not documented by Apple. qrun looks it up when it needs it. If it is gone one day, qrun still
  starts, and takes every `EPERM` for a sandbox.
- Inside a macOS sandbox that allows the file, one that is locked in the Finder is blamed on the sandbox.
- SELinux counts as the mode of the file, because access(2) asks it too. (Read, not tried.)
- Tried on Linux by hand: bubblewrap, seccomp, Landlock, `fakeroot`, a folder of root, `chattr +i`. The harnesses
  themselves were not used.
- Updated: [daemon](../features/daemon.md), [architecture](../architecture.md), the README.
