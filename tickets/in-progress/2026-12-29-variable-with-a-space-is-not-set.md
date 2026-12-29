---
title: Let a variable in front of the command have a value with a space
status: in-progress
milestone: 3. Released
priority: P2
area: cli
created: 2026-12-29
raised-by: agent
owner: loop-implementer
branch: 2026-12-29-variable-with-a-space-is-not-set
rejections: 0
---

## Problem

The block for agents, `docs/using.md` and `docs/features/run.md` ("Behaviour", 2) say to put a variable into the command, `qrun run -- MODE=new CMD`. That works only if the value needs
no quoting. With a space, or any character outside `A-Z a-z 0-9 _ @ % + = : , . / -`, the job fails:

```
$ qrun run -- RUSTFLAGS="-C target-cpu=native" printenv RUSTFLAGS
qrun: 1 line
/bin/sh: RUSTFLAGS=-C target-cpu=native: command not found
qrun: task 12 failed (exit 127), ...
```

`quote` in `src/quote.rs` puts the whole argument in quotes, name included, and a shell then takes it for the name of a program. `RUSTFLAGS` and `CFLAGS` are what an agent
that benchmarks is most likely to put there. No doc says it. `qrun run -- env RUSTFLAGS="-C target-cpu=native" CMD` works.

P2 and not P1: it fails at once and says why, no result is wrong, and `env` is a way round. But the block is built into the program, so the text of 0.2.0 stays with everybody who installs
it. So it is best done before the release.

## Acceptance criteria

- [ ] `qrun run -- A='x y' B='p*q' printenv A` prints `x y`: in each argument before the command that is `NAME=value` with a valid name, only the value is quoted.
- [ ] What comes after the command is quoted as before: in `qrun run -- echo A='x y'` the argument arrives as written.
- [ ] Tests show both, and the first fails without the change. `docs/features/run.md` says it and names them.
- [ ] If it is decided not to do this, the three texts and the README name `env` for such a value.

## Notes

- `docs/research/2026-12-29-a-variable-with-a-space.md`, part 1.

## Log

- 2026-12-29: filed.
