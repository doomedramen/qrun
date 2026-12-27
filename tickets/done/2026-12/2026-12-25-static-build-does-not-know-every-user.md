---
title: Find the home folder of users from a directory service in the static Linux build
status: done
milestone: 3. Released
priority: P1
area: release
created: 2026-12-25
raised-by: agent
owner: loop-implementer
branch: 2026-12-25-static-build-does-not-know-every-user
rejections: 0
---

## Problem

`docs/features/daemon.md` ("Starting") says that a user has one queue, whatever `HOME` says. qrun takes the home
folder from the user database with `getpwuid_r` (`database_home` in `src/config.rs`).

The Linux binaries we plan to release are static (musl). There `getpwuid_r` reads only `/etc/passwd`, and asks `nscd` if
that runs. A user from LDAP, SSSD or another source in `/etc/nsswitch.conf` has no entry, so `HOME` counts. Two commands
with different `HOME`s then have two daemons, and jobs of one group overlap without a word ("Must never happen" in
`docs/goals.md`). A build with glibc, which CI tests, does not have this.

Found by reading (`docs/research/2026-12-25-released-build-against-the-tested-one.md`, part 1), then shown by a run (`docs/research/2026-12-27-a-strangers-first-install.md`, part 2).

## Acceptance criteria

- [x] Shown first, on Linux with a musl build: a user whom `getent passwd UID` finds and `/etc/passwd` does not have gets
      two daemons with two `HOME`s. If it does not happen, the ticket is closed with that evidence.
- [x] After the change both commands use one daemon, in the folder that `getent` names.
- [x] A user without any entry, and a system without `getent`, work as before: `HOME` counts, nothing is printed.
- [x] A lookup that hangs or fails does not hang qrun.
- [x] `docs/features/daemon.md` and the decision `2026-12-24-the-user-names-the-queue.md` agree with it.

## Notes

- A possible way: only where `getpwuid_r` finds no entry on Linux, run `getent passwd UID` and take its sixth field.
- To get such a user in a container of `ubuntu:24.04` without a directory server, as root: `apt-get install libnss-extrausers`, the line
  `passwd: files extrausers` in `/etc/nsswitch.conf`, and `dora:x:5001:5001:Dora:/home/dora:/bin/sh` in `/var/lib/extrausers/passwd`. Then `docker exec -u 5001:5001`.
- A static build in the Linux machine needs no `musl-tools`: `CC_aarch64_unknown_linux_musl=gcc cargo build --release --locked --target aarch64-unknown-linux-musl`.
- `getent` is there in `alpine:3`, `ubuntu:24.04` and `debian:stable-slim`.
- The line about the home of another user (`other_users_home`) uses the same lookup.

## Log

- 2026-12-25: filed by the research turn on CLI release practice.
- 2026-12-26: checked while preparing milestone 3: still so in `src/config.rs`. It is the first ticket that needs a musl build that links and
  runs; what that takes goes into the log for `2026-12-24-release-binaries.md`.
- 2026-12-27: the first criterion shown by the research turn on CLI release practice, with the static build of 42af1a8 and the user of the notes. Two `submit` calls with
  `HOME=/tmp/h1` and `HOME=/tmp/h2` gave two daemons, and two jobs of the group `heavy` started in the same second. A glibc build of the same source, and the static one with the
  user in `/etc/passwd`: one daemon in `/home/dora`, one job after the other.
- 2026-12-27: done, with `docs/decisions/2026-12-27-the-static-build-asks-getent.md`. The static build reads `/etc/passwd` itself, then runs `getent passwd UID` by its fixed
  path, with a clean environment and 5 seconds. No clear answer: one line, exit 2, no queue is touched. Other builds look up as before (`cfg!(target_env = "musl")`).
  Not as in the notes: with `getpwuid_r` first, an `nscd` that never answers kept the process from exiting, for two minutes until it was killed, although the lookup had a time limit.
  - By hand with the static release build of caa1ad2 in `ubuntu:24.04`, `docker run --init`, no systemd, user 5001 of the notes:

    | Case | Result |
    |---|---|
    | `submit` with `HOME=/tmp/h1`, then with `/tmp/h2` | `queued task 1 in group heavy, 1 ahead`; one daemon, in `/home/dora` |
    | a `getent` with another answer in `PATH` and the current folder; `PATH` empty; a broken `LD_PRELOAD`; `HOME` unset; SIGCHLD ignored | the queue in `/home/dora` |
    | user 4242 without an entry; no `getent` | `HOME` counts, nothing about it is printed, exit 0 |
    | `getent` that sleeps | exit 2 after 5.0 s, the process is gone; `instructions` works |
    | the same with `QRUN_HOME`: `submit`; `status` that starts the daemon; `submit` with `QRUN_CONFIG` too | exit 125 after 5 s; exit 0 after 10 s; exit 0 after 10 s |
    | `getent` with exit 1, with five fields, or not executable for the user | one line, exit 2 |
    | an entry whose folder does not exist | `HOME` counts, as in the other builds |
    | `nscd` socket that never answers | exit 2 after 5 s; root, who is in `/etc/passwd`, 2 ms |
    | root with `HOME=/home/dora` | the line about the home of another user, also when `getent` hangs (after 5 s) |
    | `getent` only in `/run/current-system/sw/bin` | the queue in `/home/dora` |

  - Cost, mean of 200 calls of `qrun log 0`: 0.44 ms for root, for whom `strace` shows no `getent`; 0.90 ms for user 5001.
  - A directory server that is down and says so at once looks like an unknown user, in the glibc build too: raised as
    `2026-12-27-a-dead-directory-server-looks-like-an-unknown-user.md`.
  - Checks. macOS: `cargo build`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check`: clean. `scripts/q run -g heavy -- cargo test`: exit 0 (task 910); after the docs
    were written `cargo test --test docs`: exit 0 (task 913). Linux machine, arm64, at caa1ad2: clippy clean for both targets;
    `cargo test --locked --no-fail-fast`: exit 0 (task 911), and with `--target aarch64-unknown-linux-musl`: exit 0 (task 912), 366 tests each.
  - For `2026-12-24-release-binaries.md`, what the musl build needed: the target from `rustup`, the ordinary `gcc`, and `CC_aarch64_unknown_linux_musl=gcc` for clippy, test and
    release builds alike. No `musl-tools`, no linker setting, no change to `Cargo.toml`. The release binary is 9.8 MB and runs in `ubuntu:24.04`. The debug
    builds of both targets and the static release build take 4.3 GB. `x86_64` was not built.
- 2026-12-27: the changes of the review, after a rebase onto d3b3abd (one conflict, in `docs/architecture.md`, both sides kept).
  1. Lines of `/etc/passwd` that begin with `#`, `+` or `-` are no entries, as with glibc; cases in `the_answer_of_getent_is_read`.
  2. An empty `HOME` counts as unset in the static build and leads past musl, and the queue is looked up before `HOME`. No test: only root can make the
     socket of `nscd` (`docs/features/daemon.md`, "Not tested").
  3. The ticket on a dead directory server is P2.
  - By hand with the static debug build of f93c45b in `ubuntu:24.04`: with a commented line of a missing folder before the entry of user 5002, two `HOME`s gave
    one queue, in `/home/erin`. With an `nscd` that never answers and `HOME` empty or unset, `log 0` ended with exit 2 after 5 s, and
    `status` with `QRUN_HOME`, also with `QRUN_CONFIG`, with exit 2 after 20 to 21 s.
  - Checks at f93c45b: clippy clean on macOS and for the static target on Linux, `cargo fmt --check` clean. `scripts/q run -g heavy -- gtimeout 600 cargo test` on macOS: exit 0, 376 tests
    (task 924). `timeout 600 cargo test --locked --no-fail-fast --target aarch64-unknown-linux-musl` in the Linux machine: exit 0, 376 tests (task 928).
- 2026-12-27: review approved; the changes it asked for are made. Merged. Changed: the static Linux build reads `/etc/passwd` itself and then asks `getent` for the home folder.
  Checks on the rebased branch, all exit 0: macOS `cargo build`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check`, `cargo test --no-run`,
  `scripts/q run -g heavy -- gtimeout 600 cargo test` (task 931); Linux arm64 clippy and `cargo test --locked` (task 930), and `cargo test --locked --target aarch64-unknown-linux-musl` (task 932).
