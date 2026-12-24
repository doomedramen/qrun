---
title: Make the config file set a group's limit on every queueing command
status: in-progress
milestone: 1. Agreed behaviour
priority: P1
area: queue
created: 2026-12-24
raised-by: agent
owner: loop-implementer
branch: 2026-12-24-config-sets-group-limit
rejections: 0
blocked-by: 2026-12-24-typed-pueue-client.md
---

## Problem

`docs/features/groups.md` says the config wins: each time `run` or `submit` queues or
attaches, the pueue group's limit is made equal to the config's value (or 1). Today
`Client::ensure_group` in `src/pueue.rs` sets the limit only when it creates the
group, so an edit to `~/.config/qrun/config.toml` has no effect and a wrong limit in
pueue can let jobs overlap ("Must never happen" in `docs/goals.md`).

Also: `Config::parse` in `src/config.rs` casts the limit with `n as u32`, so a number
above 32 bits wraps and can become 0.

## Acceptance criteria

- [ ] After the limit of an existing group is changed in the config file, the next
      `run` or `submit` in that group (also one that attaches by dedupe) leaves pueue's
      limit for that group equal to the file's value. Integration test, using a
      private group.
- [ ] A group not in the file is set to 1, also when pueue had another limit.
- [ ] Nothing is printed when a limit is set or changed.
- [ ] If the limit cannot be set, the command prints one line, exits 125, and has
      queued nothing.
- [ ] A limit that does not fit in 32 bits is rejected with the existing
      `qrun: bad config: group NAME needs an integer limit >= 1` message. Unit test.
- [ ] A limit too big for the TOML parser (`gpu = 99999999999999999999`, which now prints
      `line 2: number too large to fit in target type`) and `docs/features/groups.md`,
      which calls any limit over 32 bits a bad limit with the message above, agree: fix
      the code or the doc.
- [ ] Each new test fails on the commit before the change; the log names the command
      that showed it.
- [ ] The "Groups" section of `README.md` matches `docs/features/groups.md`, and the
      "Not yet built" note is removed from that doc.

## Notes

`2026-12-24-typed-pueue-client.md` rewrites `src/pueue.rs` first; names given here may
have changed.

`docs/features/groups.md`, `docs/decisions/2026-12-24-cancelled-exit-130.md`,
`docs/decisions/2026-12-24-milestone-1-details.md`. Lowering a limit must not kill or
pause running tasks.

## Log

- 2026-12-24: filed.
