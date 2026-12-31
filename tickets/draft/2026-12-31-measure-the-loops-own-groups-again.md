---
title: Measure at the next tune-up what the loop's own queue groups and its rules for landing have brought
status: draft
milestone: 4. After the release
priority: P3
area: tests
created: 2026-12-31
raised-by: agent
owner: unassigned
branch:
rejections: 0
---

## Problem

Since 2026-12-31 full suites run in groups of the loop's own, several branches land with one suite, and some suites are left out
([decision](../../docs/decisions/2026-12-31-the-loop-has-queue-groups-of-its-own-and-lands-in-stacks.md)). Whether that helps is known only once there are tickets that were worked on this way. It is a draft because it cannot be done
before the next tune-up, which takes it along (`.loop/roles/tune-up.md`, step 1).

## Acceptance criteria

- [ ] The finding of the next tune-up has these numbers beside the old ones: the mean wait of a full suite on the Mac (39 minutes in `heavy`, 1 minute in `qrun-mac`), the full suites on the Mac for each closed ticket (2.9), and the
      share that fails or is killed (13 of 64 in `heavy`, 16 of 37 in `qrun-mac`).
- [ ] What did not help has a ticket to undo it.

## Notes

- The old numbers and how they were taken: `docs/research/2026-12-30-tune-up.md`.

## Log

- 2026-12-31: split off from `2026-12-30-write-down-how-the-loop-queues-and-lands.md`, so that that one can close.
