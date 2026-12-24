---
title: Launch the daemon through the operating system, at full priority
status: open
milestone: 1. Agreed behaviour
priority: P1
area: daemon
created: 2026-12-24
raised-by: human
owner: unassigned
branch:
rejections: 0
blocked-by: 2026-12-24-built-in-daemon.md
---

## Problem

A daemon started from an agent's shell takes on that shell's priority and sandbox, and
passes both to every job of every agent. A daemon that launchd starts without a
`ProcessType` is throttled: under load its jobs got 7 to 13 times less CPU than a shell
(`docs/research/2026-12-24-queued-job-priority.md`), which makes benchmark results
wrong. `docs/features/daemon.md` ("How it is launched") says how it has to be. The
ticket `2026-12-24-built-in-daemon.md` starts it as a plain detached process.

## Acceptance criteria

- [ ] macOS: launchd launches the daemon with `ProcessType` `Interactive`. Nothing is
      written to `~/Library/LaunchAgents`.
- [ ] macOS: `ps -o pri=` of a queued job shows 31, the value of an ordinary process,
      also when the command that started the daemon ran at reduced priority
      (`taskpolicy -c utility qrun ...`). Compare with 31 and not with the test's own
      shell, which may be throttled itself.
- [ ] macOS: the daemon is started by a command inside a sandbox (`sandbox-exec`) that
      forbids writing to one directory. A job queued from outside the sandbox can write
      there.
- [ ] macOS: when launchd refuses, one line says to run `qrun status` once in a
      terminal, exit 2, and no plain process is started.
- [ ] macOS: where there is no graphical login (no `gui/<uid>` domain, as over SSH) the
      `user/<uid>` domain is used. The log says whether this was run for real or only
      unit-tested.
- [ ] A daemon that answers is used as it is, whichever `qrun` binary started it: a start
      never stops or replaces a running daemon. Only when none is running is a definition
      left in launchd by an earlier start, or by another path of the binary, replaced.
- [ ] Linux: a transient systemd user unit when a user manager answers, otherwise the
      detached process. The choice is unit-tested; runs on Linux follow in milestone 2.
- [ ] Two `QRUN_HOME`s have two daemons and two launchd labels. After `cargo test`,
      launchd holds no label of a test, in the `gui/<uid>` or the `user/<uid>` domain.
- [ ] Each behaviour has a test where one is possible. Where none is, the log names the
      command that was run by hand and its result.
- [ ] The "not yet built" notes are gone from `docs/features/daemon.md` and
      `docs/architecture.md`. `README.md` has a short paragraph on sandboxes
      (`docs/features/daemon.md`, "Sandboxed agents").

## Notes

- `docs/decisions/2026-12-24-built-in-daemon.md`, and the proof,
  `docs/research/2026-12-24-built-in-daemon-proof.md`.
- `ps -o pri=` shows 20 for a throttled job and 31 for an ordinary shell.
- Never touch the launchd job `dev.qrun.pueued`: it is the machine's shared pueue
  daemon, and jobs of other projects run in it.

## Log

- 2026-12-24: filed, as a warning and a LaunchAgent for people to install.
- 2026-12-24: parked. The human asked whether this suits other people; it does not.
- 2026-12-24: the human answered: qrun carries its own daemon, built right after the
  rename. Rewritten as the part that launches it.
