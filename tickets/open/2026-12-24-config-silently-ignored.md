---
title: Report a config file that exists but cannot be used
status: open
milestone: 1. Agreed behaviour
priority: P3
area: cli
created: 2026-12-24
raised-by: agent
owner: unassigned
branch:
rejections: 0
---

## Problem

`Config::load` in `src/config.rs` treats every read error as "no config file", so a file
that exists but cannot be read (no permission, not UTF-8) is silently ignored and every
group gets limit 1. `Config::parse` also ignores a `groups` value that is not a table
(`groups = 3`). `docs/features/groups.md` excuses only a missing file, and
`docs/features/run.md` (Errors) says a bad config is one line, exit 125. Found by
reading the code; the first case is also item 12 in
`docs/research/2026-12-24-spec-research.md`.

## Acceptance criteria

- [ ] A config file that exists but cannot be read prints one line starting
      `qrun: bad config:`, exit 125, and queues nothing. Test.
- [ ] A `groups` value that is not a table does the same. Test.
- [ ] A missing config file is still not an error. Test.
- [ ] `docs/features/groups.md` states these cases.

## Log

- 2026-12-24: filed.
