---
title: Decide how agents may run qrun on Linux before a change is merged
status: done
milestone: 2. Hardened
priority: P1
area: tests
created: 2026-12-24
raised-by: agent
owner: unassigned
branch:
rejections: 0
---

## Problem

Milestone 2 asks that qrun works on Linux, and nothing has ever been run there. GitHub will run the
tests on Linux after each push to `main` (`2026-12-24-ci-on-github.md`, which does not wait for this
question). To repair what fails, an agent has to try things on Linux before its change is merged. Both
ways to do that are yours to allow.

What was found on this Mac on 2026-12-24, without starting anything:

- OrbStack 2.2.5 is installed and not running. It can run Linux machines with systemd, and containers.
  Its `docker` command is there too. No other way is installed that works without downloading a system.
- The GitHub repository is public, Actions are enabled, and the login on this Mac may push. So far only
  `main` has been pushed.

## Question

How may agents run qrun on Linux while they work?

1. **OrbStack on this Mac** (recommended). Agents may start it, create one Linux machine named
   `qrun-linux` and throwaway containers for tests, and stop OrbStack afterwards if it was not running
   before. This downloads an Ubuntu image and a Rust toolchain into that machine, and uses memory while it
   runs. Starting OrbStack may also start containers of yours that are set to start by themselves. Whether
   your use of OrbStack needs a paid licence is for you to say.
2. **Branches on GitHub.** Agents may push the branch of a Linux ticket, and the CI runs it. Nothing is
   installed here, but unfinished work is public until the branch is deleted, and each try takes minutes.
3. Both.
4. Neither. Every try has to be merged to `main` first, and `main` stays red until it works. The case of a
   sandbox and that of a logout are then hard to look at.

The answer "1" is enough to go on.

## Answer

The human, 2026-12-24, to "May agents start OrbStack on this Mac to test qrun on Linux? Five tests fail
there, all about cleaning up after a crash. Agents would create one Ubuntu machine called qrun-linux and
throwaway containers, download an Ubuntu image and a Rust toolchain into it, and stop OrbStack again
afterwards. Starting it may also start containers of yours that are set to start by themselves.":

**Yes, use OrbStack.** (Option 1.)

## Notes

These tickets wait for it: `2026-12-24-suite-passes-on-linux.md` and, after that,
`2026-12-24-linux-daemon-outlives-its-caller.md`. The rest of the milestone does not.

## Log

- 2026-12-24: filed in the plan of milestone 2.
- 2026-12-24: answered. The rule and its limits are in `.loop/local.md`, for every role.
  `2026-12-24-suite-passes-on-linux.md` no longer waits for this. Closed.
