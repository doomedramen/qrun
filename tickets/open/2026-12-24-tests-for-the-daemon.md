---
title: Name a test for every statement about the daemon
status: open
milestone: 2. Hardened
priority: P2
area: tests
created: 2026-12-24
raised-by: agent
owner: unassigned
branch:
rejections: 0
blocked-by: 2026-12-24-tests-for-the-commands.md, 2026-12-24-job-reading-input-hangs.md, 2026-12-24-queue-file-cannot-be-saved.md, 2026-12-24-daemon-upgrade.md, 2026-12-24-unreadable-queue-file.md, 2026-12-24-say-when-a-sandbox-blocks-qrun.md, 2026-12-24-suite-passes-on-linux.md, 2026-12-24-linux-daemon-outlives-its-caller.md, 2026-12-24-end-what-a-finished-job-leaves.md
---

## Problem

`docs/features/daemon.md` makes the most statements of all feature docs, for two systems and three ways
of launching, and has no "Works when" section. The milestone asks for a named test for each.

## Acceptance criteria

- [ ] `docs/features/daemon.md` ends with "Works when" in the form that `docs/README.md` ("Writing a doc")
      describes: for each section the tests, and whether a test runs on macOS only, on Linux only or on
      both.
- [ ] Every statement was looked at, and the test named for it fails if the statement is made false.
      Statements without a test get one. The log lists the tests that were added.
- [ ] What cannot be tested (a logout, a restart of the machine, the sandbox of a real agent) is listed as
      not tested, with the reason and where it was shown by hand, if it was.
- [ ] The check from `2026-12-24-tests-for-the-commands.md` covers `daemon.md` too.
- [ ] The last run of the CI on `main` before this ticket is green on macOS and Linux (`gh run list --branch
      main`). The log names the run.
- [ ] The whole suite still takes less than 5 minutes in the queue (`.loop/local.md`). The log gives the
      time.

## Notes

- Tests that need launchd are in `mod launchd` in `tests/integration.rs`.

## Log

- 2026-12-24: filed in the plan of milestone 2. It comes last, after the tickets that change this doc.
- 2026-12-24: waits for `2026-12-24-end-what-a-finished-job-leaves.md` too, which changes this doc.
