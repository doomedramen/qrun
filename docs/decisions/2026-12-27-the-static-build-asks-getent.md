# The static Linux build asks `getent` for a user's home folder, and refuses to go on without an answer

| Field | Value |
|---|---|
| Date | 2026-12-27 |
| Made by | agent |
| Ticket | 2026-12-25-static-build-does-not-know-every-user.md |
| Status | to review; the hole in the first point of "Consequences" is closed by 2026-12-27-a-daemon-remembers-the-users-home.md for as long as a daemon runs that was started before |

## Decision

This is about the static build (musl) alone. The build for macOS and the one with glibc look the user up as before.

- It reads `/etc/passwd` itself, without the lines that begin with `#`, `+` or `-`, which glibc takes for no entries either. Only a user who is not there costs a call of another program: `getent passwd UID`. Its sixth field is the
  home folder, and [the older decision](2026-12-24-the-user-names-the-queue.md) says when that folder counts.
- It runs `/usr/bin/getent`, or that of NixOS in `/run/current-system/sw/bin`. It does not look in `PATH`, and `getent` gets nothing of the
  caller's environment.
- No `getent` on the system, or exit 2 ("not found") from it: there is no entry, so `HOME` counts and nothing is said, as before.
- Everything else is not an answer: nothing within 5 seconds (it is killed then), another exit code, a `getent` that may not be run, or text that is no
  entry of that user with seven fields. The command ends with one line and exit 2, before it touches a queue. It does not turn to `HOME`.
- With `QRUN_HOME` the queue is known without a lookup. Only `run` and `submit` without `QRUN_CONFIG` still need the home folder, for the limits
  of the groups. Without an answer they end with exit 125, like every other fault of the config.
- Where the lookup of the owner of `HOME` gives no answer, the line that this is the home of another user is printed.

## Why

Priority 1 in [goals](../goals.md), correctness: jobs of one group never overlap. If a command without an answer went on by `HOME`, a user could
have two queues in turn: the first command gets an answer, the next one does not, and their jobs overlap without a word. A command that ends with an
error can be repeated.

- `PATH`, `LD_PRELOAD` and the like differ between callers. With them two commands could get two answers.
- A colon inside a field moves the others, so a line with more or fewer than seven fields cannot be read with certainty.
- 5 seconds is what a command gives the daemon too. A daemon that starts as a detached process may have to look the folder up again, within the 10 seconds that
  a command waits for it. A longer limit would not be safer: a real `nslcd` whose server takes no connection says "not found" after 10 seconds.

## Alternatives considered

- `HOME` after a lookup that hangs: see "Why".
- `getpwuid_r` of musl first, as the ticket had it: it asks `nscd` when the user is not in the file, and has no time limit for that. In a
  thread of its own it can be left behind, but musl then waits for that thread when the process exits. Tried: the error was printed after 10 seconds, and the
  command still had not ended after two minutes. The `getent` of the system asks `nscd` too, and can be killed.
- Remembering the folder of the last answer: there is no place for it that does not itself depend on `HOME`, but for shared ones such as `/tmp`.
- To speak to SSSD or an LDAP server directly: much code for what `getent` does.

## Consequences

- One hole is left, and the build with glibc has it too: `getent` says "not found" also when the directory service is off or its server refuses. `HOME`
  counts then, and a command with another `HOME` has a second queue. Tried with `nslcd` in a container, with both builds
  (ticket `2026-12-27-a-dead-directory-server-looks-like-an-unknown-user.md`).
- A user whose entry `getent` cannot give as one line of seven fields has to set `QRUN_HOME` and `QRUN_CONFIG`.
- A user who is not in `/etc/passwd` pays about half a millisecond more for each command. For everybody else no program is started.
- Not tried: NixOS itself, only a `getent` in that place. That it is there is from memory.
- Updated: [daemon](../features/daemon.md), [groups](../features/groups.md), [architecture](../architecture.md).
