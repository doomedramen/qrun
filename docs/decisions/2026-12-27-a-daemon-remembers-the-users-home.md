# On Linux, a running daemon tells the home folder of a user whom the user database does not know any more

| Field | Value |
|---|---|
| Date | 2026-12-27 |
| Made by | agent |
| Ticket | 2026-12-27-a-dead-directory-server-looks-like-an-unknown-user.md |
| Status | to review |

## Decision

- A daemon whose queue lies in the folder that the user database names is started with the mark `QRUN_HOME_OF_USER=1` in its
  environment. Only on Linux, and not with `QRUN_HOME`.
- Where the database says that there is no such user, a command on Linux looks through `/proc` for a daemon of this user with that
  mark, as [for a lost daemon](2026-12-25-a-lost-daemon-is-found-in-proc.md): the same user, the command line `qrun daemon`, no `QRUN_HOME`, and the
  same folder at that path. If there is one, its `HOME` counts as if the database had named it. Nothing is printed.
- If there is none, `HOME` counts, as before.

## Why

- Correctness, priority 1 in [goals](../goals.md): with the directory service off, a command with another `HOME` had a second daemon beside
  the first, and jobs of one group overlapped without a word.
- "No such user" and "the service is down" look the same from `getent`, and in general from `getpwuid_r` too. The daemon was started when the
  answer was there, so it knows.
- The command goes on in the right queue. An error would stop a user whose queue is known.
- A user who really has no entry has no daemon with the mark, so nothing changes: a queue for each `HOME`, and nothing printed.

## Alternatives considered

- **The errno of `getpwuid_r`**: only the build with glibc has it. Its man page lists several codes that can mean "not found", so an error made of them could
  stop users without an entry in containers.
- **Any daemon of the user that has another `HOME`, without a mark**: it covers more (see "Consequences"), but takes away the queue for each `HOME` of
  users without an entry, which [the older decision](2026-12-24-the-user-names-the-queue.md) keeps.
- **Refuse where `/etc/nsswitch.conf` names a directory service**: it would stop every user without an entry on such a system, also while the service works.
- **Leave it as a known limit**: the cure is one variable and a search that was there already.

## Consequences

- Still two queues, where no daemon with the mark can be found:
  - No daemon ran when the service went down. Commands with two `HOME`s then have two queues, and if one of them is not the user's folder, a third
    command has another one when the service is back.
  - The daemon was started by an older qrun. It ends after 10 minutes without a job.
  - The command cannot see the daemon's process: another container or a sandbox with process ids of its own.
  - macOS, which has no `/proc`. Not tried there.
- Only a user whom the database does not know pays for the search: about 3 microseconds for each process of their own that is to be seen. That was lost in the noise with 8
  processes, and 1.2 ms with 409 (container, arm64). For all others nothing is searched.
- The name of the variable and its meaning must stay the same in later versions.
- The hole named in [the decision on `getent`](2026-12-27-the-static-build-asks-getent.md) is closed for as long as the daemon runs.
- Tried in a container with `slapd` and `nslcd`, in both builds, with the service off and with a server that refuses.
- Updated: [daemon](../features/daemon.md), [architecture](../architecture.md).
