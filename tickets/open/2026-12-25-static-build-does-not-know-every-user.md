---
title: Find the home folder of users from a directory service in the static Linux build
status: open
milestone: 3. Released
priority: P1
area: release
created: 2026-12-25
raised-by: agent
owner: unassigned
branch:
rejections: 0
---

## Problem

`docs/features/daemon.md` ("Starting") says that a user has one queue, whatever `HOME` says. qrun takes the home
folder from the user database with `getpwuid_r` (`database_home` in `src/config.rs`).

The Linux binaries we plan to release are static (musl). There `getpwuid_r` reads only `/etc/passwd`, and asks `nscd` if
that runs. A user from LDAP, SSSD or another source in `/etc/nsswitch.conf` has no entry, so `HOME` counts. Two commands
with different `HOME`s then have two daemons, and jobs of one group overlap without a word ("Must never happen" in
`docs/goals.md`). A build with glibc, which CI tests, does not have this.

Found by reading (`docs/research/2026-12-25-released-build-against-the-tested-one.md`, part 1), not by a run.

## Acceptance criteria

- [ ] Shown first, on Linux with a musl build: a user whom `getent passwd UID` finds and `/etc/passwd` does not have gets
      two daemons with two `HOME`s. If it does not happen, the ticket is closed with that evidence.
- [ ] After the change both commands use one daemon, in the folder that `getent` names.
- [ ] A user without any entry, and a system without `getent`, work as before: `HOME` counts, nothing is printed.
- [ ] A lookup that hangs or fails does not hang qrun.
- [ ] `docs/features/daemon.md` and the decision `2026-12-24-the-user-names-the-queue.md` agree with it.

## Notes

- A possible way: only where `getpwuid_r` finds no entry on Linux, run `getent passwd UID` and take its sixth field.
- To get such a user in a container without a directory server: the package `libnss-extrausers`, which reads
  `/var/lib/extrausers/passwd`, may do. Not tried.
- The line about the home of another user (`other_users_home`) uses the same lookup.

## Log

- 2026-12-25: filed by the research turn on CLI release practice.
- 2026-12-26: checked while preparing milestone 3: still so in `src/config.rs`. It is the first ticket that needs a musl build that links and
  runs; what that takes goes into the log for `2026-12-24-release-binaries.md`.
