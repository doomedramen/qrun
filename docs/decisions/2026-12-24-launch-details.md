# The launchd definition is kept and reused, and a start never stops a process

| Field | Value |
|---|---|
| Date | 2026-12-24 |
| Made by | agent |
| Ticket | 2026-12-24-daemon-reduced-priority.md |
| Status | to review |

## Decision

- On macOS the daemon's launchd definition stays loaded when the daemon ends. The next start
  uses it again (`launchctl kickstart`) if it is still the right one, and otherwise unloads it
  and loads a new one.
- If launchd still runs a process under the daemon's label that cannot be reached, qrun does
  not touch it. It waits, and after 10 seconds says which process it is, exit 2.
- A job's limit on open files on macOS is `kern.maxfilesperproc` (61440 on the author's Mac).
  On Linux qrun does not change the limit.
- A detached daemon gets umask 022, default signal actions and nice value 0, as far as the
  system allows that.

## Why

Priority 1 in [goals](../goals.md), correctness: no lost job, never two daemons.

- launchd lets a sandboxed caller start a definition it already holds, but not load one
  ([finding](../research/2026-12-24-agent-sandboxes.md)). Keeping it makes a restart work in
  more places.
- The unreachable process may be running somebody's job. Stopping it loses that job, and a
  second daemon beside it could overlap with it.
- The kernel stops a process at `kern.maxfilesperproc` even when its limit says "unlimited"
  (tried: 61437 more files, then an error). A higher number would promise what no job can
  have, and slows programs that close every possible file.
- On Linux a soft limit of 1024 is normal, and programs that use `select` rely on it.

## Alternatives considered

- Unload the definition after each daemon: needs a process that outlives the daemon.
- Stop the unreachable process and start afresh: loses its running job.
- An unlimited number of open files: see above.

## Consequences

- After the directory of a running daemon is deleted, qrun does not work until that process
  is ended by hand. The message names it.
- Updated: [daemon](../features/daemon.md), [architecture](../architecture.md).
