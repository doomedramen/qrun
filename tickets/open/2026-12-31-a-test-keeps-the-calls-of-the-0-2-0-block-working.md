---
title: Keep the calls that the block for agents of 0.2.0 names working, with a test
status: open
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

`docs/using.md` ("What stays the same") promises that whatever the block for agents of 0.2.0 or later tells an agent to do goes on working
([decision](../../docs/decisions/2026-12-31-what-stays-the-same-is-promised-in-public.md)). The block lies in other people's `AGENTS.md`, and nothing in the tests keeps the promise: a change of the
block and the program together passes every check.

## Acceptance criteria

- [ ] The block as released with 0.2.0 (`git show v0.2.0:src/instructions.md`) is kept as a file of the tests, and is not part of the crate.
- [ ] A test runs each kind of qrun call that it names: `run`, `run -C DIR`, `run -- sh -c '...'`, `run -- NAME=value CMD`, `run -- timeout N CMD`, `submit` and `wait ID`, `status --json`, `cancel ID`, and `-g GROUP`. Calls that
      other tests already keep are named with their test, not run twice.
- [ ] `docs/releasing.md` says when a newer block is added.

## Log

- 2026-12-31: filed while working on `2026-12-29-what-stays-the-same-after-0-2-0.md`, whose notes ask for such a test.
