---
title: Do not take a user for unknown while the directory server is down
status: done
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

- [x] With the service off, a user with a daemon in the home folder of the database gets no second queue from a command with another `HOME`, in the glibc
      build and in the static one. The command uses the queue that is there, or ends with one line.
- [x] A user who really has no entry works as before: `HOME` counts, nothing is printed.
- [x] `docs/features/daemon.md` and `docs/decisions/2026-12-27-the-static-build-asks-getent.md` agree with it.

## Notes

- For glibc: tell an error of `getpwuid_r` from "not found". Its man page lists several codes that can mean "not found", so look at what the modules `sss`, `ldap` and `systemd` give.
- For both: jobs can overlap only with a daemon that runs. Before a command goes by `HOME`, it could look for a daemon of the same user without
  `QRUN_HOME` and with another `HOME`. `src/lost.rs` already reads the variables of daemons from `/proc`.

## Log

- 2026-12-27: filed from the work on `2026-12-25-static-build-does-not-know-every-user.md`.
- 2026-12-27: P2 instead of P1, by the review of that ticket: it takes an outage and a foreign `HOME` at once, the glibc build has it too, and
  `docs/features/daemon.md` names it.
- 2026-12-27: done, with `docs/decisions/2026-12-27-a-daemon-remembers-the-users-home.md`. On Linux a daemon in the folder of the user database gets the mark
  `QRUN_HOME_OF_USER=1`. Where the database has no entry for the user, a command looks in `/proc` for a daemon with that mark and takes its `HOME`
  (`home_of_user` in `src/lost.rs`). Not a mere second look at any daemon: a user without an entry keeps a queue for each `HOME`. The errno of glibc is not used.
  - By hand in `ubuntu:24.04` (`docker run --init`, arm64, no systemd) with `slapd` and `nslcd`, `passwd: files ldap`, release builds. User 5001, only in LDAP, ran
    `submit -- sleep 30`. Then the service was ended, `getent passwd 5001` gave exit 2, and two `submit` calls and a `run` followed with `HOME=/tmp/h1` and `/tmp/h2`:

    | Build | `nslcd` off | the server refuses |
    |---|---|---|
    | glibc, `main` at the time (without the change) | 3 daemons, task 0 in each `HOME` | 3 daemons, task 0 in each `HOME` |
    | glibc | 1 daemon, in `/home/dora`, `1 ahead`, `2 ahead`, nothing in `/tmp/h1` and `/tmp/h2` | the same |
    | static | the same | the same |

  - User 4242 without an entry, both new builds: a daemon for each `HOME`, nothing printed but `queued task 0`. The environment of a job has no `QRUN_HOME_OF_USER`.
  - Still open, and named in the docs: one trial began while LDAP did not answer yet. The first daemon was then started by `HOME`, and `/tmp/h1` and `/tmp/h2` had a queue each.
  - Cost for user 4242, `qrun log 0`, median of 150 rounds of 10 calls, before and after: 0.97 and 1.04 ms with 8 processes (within the noise of a loaded machine), 1.17 and
    2.52 ms with 409 processes of that user. Users with an entry: no search.
  - Checks. macOS: `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check`: clean; `scripts/q run -g heavy -- gtimeout 600 cargo test`: exit 0 (task 982). Linux machine,
    arm64: clippy clean for both targets; `timeout 600 cargo test --locked --no-fail-fast` for glibc (task 977) and with `--target aarch64-unknown-linux-musl` (task 979): exit 101, only
    `every_feature_doc_names_tests_that_exist` failed, because `docs/features/daemon.md` named the new test in the wrong place (task 972 on macOS too). After that
    correction, in the docs alone, `cargo test --locked --test docs` for both targets: exit 0 (task 983).
  - The folder `~/dds` in the Linux machine is still there: a safety check refused a command that removed a part of it.
- 2026-12-27: the one change the review asked for, after a rebase onto `main`: no test noticed when the daemon was started without the mark.
  `a_user_whom_the_database_forgot_keeps_the_queue` no longer sets it by hand. In a user and a mount namespace it puts a file with an entry for the user over
  `/etc/passwd`, starts the daemon with `submit`, takes the file away, and queues with three other `HOME`s. Before that, two `HOME`s without an entry give two queues.
  Where such namespaces are not allowed it says `not tested: ...` and passes.
  - Linux machine, arm64: it passes in both builds. With `false` in the place of `config::is_home_of_user()` in `definition()` it fails (exit 3 of its script: another `HOME` was used).
  - Checks: clippy clean on macOS and for both Linux targets, `cargo fmt --check` clean. `timeout 600 cargo test --locked --no-fail-fast` in the Linux machine: exit 0, 400 tests
    (task 992), and with `--target aarch64-unknown-linux-musl`: exit 0, 400 tests (task 995). The whole suite was not run on macOS again.
- 2026-12-27: merged into `main`. On Linux, a user whom the user database forgot while the directory server is down keeps the queue of the daemon that runs in
  the home folder of the database. Review: approved, its one change made (above).
  - Checks on the rebased branch. macOS: `cargo build`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check`, `cargo test --no-run`: exit 0;
    `scripts/q run -g heavy -- gtimeout 600 cargo test`: exit 0 (task 1006). Linux machine, arm64: `cargo clippy --locked --all-targets -- -D warnings` and
    `cargo test --locked`: exit 0 (task 1011); `cargo test --locked --target aarch64-unknown-linux-musl`: exit 0 (task 1015).
