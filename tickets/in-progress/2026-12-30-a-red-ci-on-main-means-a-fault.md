---
title: Make a red CI on main mean a fault
status: in-progress
milestone: 3. Released
priority: P2
area: release
created: 2026-12-30
raised-by: agent
owner: loop-implementer
branch: 2026-12-30-a-red-ci-on-main-means-a-fault
rejections: 0
---

## Problem

55 of 104 pushes to `main` have a red CI run. 29 of them are red only because GitHub had no Mac free (`The job was not acquired by Runner of type hosted even after multiple attempts`); 37 of 106 macOS jobs ended so
([finding](../../docs/research/2026-12-30-tune-up.md)). A red run is therefore no sign of a fault, and since 2026-12-29 12:38 no macOS job has finished. A release needs a green one.

40 of the pushes came less than 10 minutes after the one before, and 30 changed only docs and tickets. Each started every job.

## Acceptance criteria

- [ ] A push to `main` ends the unfinished run of an older push, or the log says why not (`concurrency` in `ci.yml`). A version tag and a run by hand are never ended by a push.
- [ ] It is looked up, with a source, what GitHub offers against "not acquired by Runner": another label for the Mac, a repeat by itself. What helps is done, at no cost in money and with the same checks on the same systems.
- [ ] `docs/architecture.md` ("CI") says how to tell a missing machine from a failed check with one command, and what to do then. Today only the part on the release workflow does.
- [ ] No check is removed or moved. `docs/checks.md` is still right.
- [ ] Two weeks later, or at the next tune-up: the share of red runs without a failed step, now 29 of 104.

## Notes

- Whether fewer runs get a Mac more often is not known: of the jobs less than 15 minutes after the last one 20 of 48 got none, of the others 17 of 57.
- Who looks at the CI after a push is point 5 of `2026-12-30-write-down-how-the-loop-queues-and-lands.md`.

## Log

- 2026-12-30: filed by the tune-up.
- 2026-12-30: raised to P2 by the orchestrator: the release builds its macOS programs on the same machines of GitHub, and the last macOS jobs were cancelled without one.
