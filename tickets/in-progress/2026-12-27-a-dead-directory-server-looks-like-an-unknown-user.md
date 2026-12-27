---
title: Do not take a user for unknown while the directory server is down
status: in-progress
milestone: 3. Released
priority: P2
area: daemon
created: 2026-12-27
raised-by: agent
owner: loop-implementer
branch: 2026-12-27-a-dead-directory-server-looks-like-an-unknown-user
rejections: 0
---

## Problem

A user has one queue, whatever `HOME` says (`docs/features/daemon.md`, "Starting"). A user of a directory service (LDAP, SSSD) loses that while the
service is off or its server refuses: the lookup says "no such user", `HOME` counts, and a command with another `HOME` gets a second daemon. Jobs of one
group then overlap without a word, which must never happen (`docs/goals.md`). It takes both, a service that is down and a `HOME` that is not the user's own.

Seen on 2026-12-27 in a container of `ubuntu:24.04` with `libnss-ldapd` and `nslcd`, for a user whose daemon already ran in `/home/dora`. With
`uri ldap://127.0.0.1/`, where nothing listens, `HOME=/tmp/h1 qrun submit -- true` of the static build and the same with `/tmp/h2` of the glibc
build queued task 0 of a new queue in that `HOME`.

| Service | `getent passwd 5001` | errno after `getpwuid` of glibc |
|---|---|---|
| `nslcd` off | exit 2 after 2 ms | 2 |
| the server refuses | exit 2 after 2 to 9 s | 2 |
| the server takes no connection | exit 2 after 10 s | not looked at |
| `passwd: files`, so really no such user | exit 2 | 0 |

`getent` does not tell the cases apart. glibc does here, but `passwd_home` in `src/config.rs` turns every error into "no entry". A server that hangs is no problem in the
static build: it ends with exit 2 after 5 seconds.

## Acceptance criteria

- [ ] With the service off, a user with a daemon in the home folder of the database gets no second queue from a command with another `HOME`, in the glibc
      build and in the static one. The command uses the queue that is there, or ends with one line.
- [ ] A user who really has no entry works as before: `HOME` counts, nothing is printed.
- [ ] `docs/features/daemon.md` and `docs/decisions/2026-12-27-the-static-build-asks-getent.md` agree with it.

## Notes

- For glibc: tell an error of `getpwuid_r` from "not found". Its man page lists several codes that can mean "not found", so look at what the modules `sss`, `ldap` and `systemd` give.
- For both: jobs can overlap only with a daemon that runs. Before a command goes by `HOME`, it could look for a daemon of the same user without
  `QRUN_HOME` and with another `HOME`. `src/lost.rs` already reads the variables of daemons from `/proc`.

## Log

- 2026-12-27: filed from the work on `2026-12-25-static-build-does-not-know-every-user.md`.
- 2026-12-27: P2 instead of P1, by the review of that ticket: it takes an outage and a foreign `HOME` at once, the glibc build has it too, and
  `docs/features/daemon.md` names it.
