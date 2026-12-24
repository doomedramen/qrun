---
title: Run jobs through a built-in, private daemon that starts by itself
status: in-progress
milestone: 1. Agreed behaviour
priority: P1
area: daemon
created: 2026-12-24
raised-by: human
owner: loop-implementer
branch: 2026-12-24-built-in-daemon
rejections: 0
blocked-by: 2026-12-24-rename-to-qrun.md, 2026-12-24-prove-built-in-daemon.md
---

## Problem

`docs/features/daemon.md` describes the built-in daemon. Today `src/pueue.rs` runs the
installed `pueue` against the user's default daemon, which people have to install and
start by hand. This ticket adds the daemon and moves qrun onto it.

Two parts have tickets of their own and are not done here. The client goes on running
the installed `pueue` program, pointed at the private daemon with `-c`, until
`2026-12-24-typed-pueue-client.md`. The daemon is started as a plain detached process on
every platform until `2026-12-24-daemon-reduced-priority.md`.

## Acceptance criteria

- [ ] `qrun daemon`, hidden from `--help`, runs pueue's daemon in the foreground inside
      the qrun process until SIGTERM. The crate `pueue` is pinned with `=`.
- [ ] The daemon's files lie where `docs/architecture.md` ("Where data lives") says, in
      a directory of mode 0700. With `QRUN_HOME` set, nothing but the config file is
      read or written outside it.
- [ ] `run`, `submit`, `wait`, `status`, `log` and `cancel` start the daemon if it is
      not running, wait until it answers (at most 10 seconds), and print nothing about
      it.
- [ ] A command that started the daemon returns as soon as its own work is done, also
      when its output is a pipe: the daemon holds none of the caller's files open.
- [ ] Ten `qrun run` of different commands, started at the same moment with no daemon
      running: one daemon, ten successes, no two jobs overlap.
- [ ] With one job running and one queued, the daemon is stopped with SIGTERM. The next
      command starts it again, the queued job runs, and no group is left paused.
- [ ] qrun sets mode 0700 when it creates the daemon's directory and does not change an
      existing one.
- [ ] The daemon cannot be started because its directory cannot be created: one line with
      the reason and the path of `daemon.log`, exit 2. A socket path that is too long:
      one line, exit 125.
- [ ] `tests/integration.rs`: every test has its own `QRUN_HOME` and daemon, stopped at
      the end also when the test fails. No test is skipped, and none uses the machine's
      pueue daemon. After `cargo test` no daemon of a test is
      left (checked by the process ids in the tests' own directories; a `qrun daemon`
      that serves the loop may be running on the same machine).
- [ ] Each behaviour above has a test.
- [ ] `README.md` no longer tells people or agents to start a pueue service, and neither
      does any message of qrun.

## Notes

- Read `docs/research/2026-12-24-built-in-daemon-proof.md` first. Where it differs from
  this ticket on a fact, the finding is right.
- Start the daemon while holding the lock file, so that only one starts, and hold it until
  the daemon answers: with two started at once, `pueue.pid` can name the dead one.
- A daemon that is killed (SIGKILL) while a job runs has a ticket of its own,
  `2026-12-24-daemon-crash-overlap.md`. It is not built here, but the way the daemon is
  started and its groups are resumed should leave room for it.
- pueue pauses a group after a restart if it held unfinished jobs (seen on a private
  daemon, 2026-12-24).
- The path of a Unix socket is limited to 103 bytes on macOS, and temporary directories
  there are about 50 long: keep the names of test directories short.

## Log

- 2026-12-24: filed.
