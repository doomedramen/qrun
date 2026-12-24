---
title: Study whether the daemon can refuse callers that are inside a sandbox
status: done
milestone: 2. Hardened
priority: P2
area: daemon
created: 2026-12-24
raised-by: human
owner: unassigned
branch:
rejections: 0
---

## Problem

The daemon runs outside every sandbox, and so do its jobs. A sandboxed agent that can reach the daemon's
socket can therefore run anything with the user's full access. In Codex with network access on, nobody has
to allow that (`docs/features/daemon.md`, "Sandboxed agents"). The daemon could refuse such a caller,
unless the config allows it. Nobody has checked whether that can be built.

The human chose to have it studied (`docs/decisions/2026-12-24-review-pack-recommendations.md`, 8), and
decides on the result. This ticket changes nothing in `src/`.

## Acceptance criteria

- [x] A finding in `docs/research/`, listed in its `README.md`, answers these, each with what was run or
      where it was read:
  - Can the daemon tell, on macOS and on Linux, that the process at the other end of a connection is in a
    sandbox: that of Claude Code, of Codex, of Cursor? How sure is it, and which ordinary callers (a
    container, a sandboxed app, a job of qrun) would it refuse by mistake?
  - Can a caller get around it: by talking to the socket without `qrun`, by ending before it is looked
    at, or by starting a daemon of its own?
  - Where would the check go? pueue's daemon accepts the connections itself. Say whether it can be done
    without changing pueue, and how much code it is.
  - What would a user see who has let `qrun` out of the sandbox on purpose, and what would the config
    say?
- [x] What can be tried on this Mac was tried with `sandbox-exec` and a `QRUN_HOME` of its own, with
      throwaway code that is not merged.
- [x] A ticket in `tickets/needs-input/` puts the result to the human in plain words: build it, build a
      part of it, or leave it, with a recommendation and what each costs. Nothing is built before the
      answer.

## Notes

- `docs/research/2026-12-24-agent-sandboxes.md` has the profiles, and what each sandbox blocks.
- A check in the command `qrun` alone is not enough: a caller can speak to the socket directly.
- Places to start, from memory and not checked: `LOCAL_PEERPID` and `sandbox_check` on macOS (the second is
  not a public interface); `SO_PEERCRED`, `/proc/PID/status` (`Seccomp`, `NoNewPrivs`) and `/proc/PID/ns`
  on Linux.
- How to run something on Linux: `.loop/local.md`.

## Log

- 2026-12-24: filed from the human's answers to the review pack of milestone 1.
- 2026-12-24 (orchestrator): it changes no code, so a research turn takes it ("Topics" in `docs/research/README.md`); do not claim it.
- 2026-12-24 (research turn): closed, all criteria met. The finding is
  `docs/research/2026-12-24-refusing-sandboxed-callers.md`, the question to the human is
  `tickets/needs-input/2026-12-24-refuse-sandboxed-callers-or-not.md`. Tried with `sandbox-exec` on the Mac and `unshare`
  on Linux, against a throwaway daemon with the check: no sandboxed caller got a job in, on the Mac or on Linux. On
  Linux `systemd-run --user` left the sandbox without qrun. Nothing in `src/` was changed.
