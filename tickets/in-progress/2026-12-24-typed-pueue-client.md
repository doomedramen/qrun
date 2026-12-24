---
title: Talk to the daemon directly and drop the pueue program
status: in-progress
milestone: 1. Agreed behaviour
priority: P1
area: queue
created: 2026-12-24
raised-by: human
owner: loop-implementer
branch: 2026-12-24-typed-pueue-client
rejections: 0
blocked-by: 2026-12-24-built-in-daemon.md
---

## Problem

With the daemon built in, `src/pueue.rs` still runs the `pueue` program and parses its
JSON. So pueue must still be installed, and two known faults remain
(`docs/research/2026-12-24-spec-research.md`, "Edge cases", 1 and 12): output that is
not UTF-8 is lost while the job is reported ok, and any failure of the program is
reported as a daemon that is not running.

## Acceptance criteria

- [ ] `src/pueue.rs` uses the blocking client and the message types of `pueue-lib`,
      pinned with `=` to the version the `pueue` crate uses. Nothing runs the `pueue`
      program, `QRUN_PUEUE` is gone, and the test suite passes with no `pueue` on
      `PATH`.
- [ ] A job's output is copied from the daemon's log file byte for byte: a job that
      prints bytes that are not UTF-8 has exactly those bytes in its saved log. `log ID`
      on a running job gives what it has printed so far.
- [ ] `run` and `wait` return within 1 second of the end of the job. While they wait, the
      pause between two questions to the daemon is a constant of at least 250 ms.
- [ ] The daemon is stopped with SIGTERM while one `run` is blocked on a running job and
      another on a queued one. The first reports its job as killed, exit 137. The second
      goes on waiting and reports its job as usual.
- [ ] An error answer from the daemon is printed as one line with its reason, exit 125.
      Exit 2 is only for a daemon that cannot be started or reached.
- [ ] A variable in the caller's environment that is not UTF-8 is left out of the job's
      environment and does not make the command fail.
- [ ] Each behaviour above has a test, and no existing test is weakened.
- [ ] `README.md` (Install) no longer asks for pueue. The "not yet built" notes in
      `docs/architecture.md` and `docs/features/daemon.md` name only what is still
      missing.
- [ ] A daemon that is alive but frozen (SIGSTOP) does not block `qrun status` for ever:
      the client has a timeout.

## Notes

- `docs/architecture.md` ("Parts", "How a job flows"), `docs/features/daemon.md`
  ("When the daemon goes away"), and the proof,
  `docs/research/2026-12-24-built-in-daemon-proof.md`.
- Keep the public shape of `Client`, `Task`, `State` and `Outcome` where it fits, so
  that `src/cmd.rs` changes little.

## Log

- 2026-12-24: filed.
- 2026-12-24: from the review of `2026-12-24-built-in-daemon.md`: with the daemon stopped
  by SIGSTOP, `qrun status` blocked with no limit (cut off at 25s).
- 2026-12-24: the merged `2026-12-24-built-in-daemon.md` already makes a blocked `run`
  survive a daemon restart (`docs/decisions/2026-12-24-daemon-lifetime-lock.md`). This
  ticket must keep that.
