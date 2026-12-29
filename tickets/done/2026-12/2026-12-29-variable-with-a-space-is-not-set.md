---
title: Let a variable in front of the command have a value with a space
status: done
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

- [x] `qrun run -- A='x y' B='p*q' printenv A` prints `x y`: in each argument before the command that is `NAME=value` with a valid name, only the value is quoted.
- [x] What comes after the command is quoted as before: in `qrun run -- echo A='x y'` the argument arrives as written.
- [x] Tests show both, and the first fails without the change. `docs/features/run.md` says it and names them.
- [ ] If it is decided not to do this, the three texts and the README name `env` for such a value.

## Notes

- `docs/research/2026-12-29-a-variable-with-a-space.md`, part 1.

## Log

- 2026-12-29: filed.
- 2026-12-29 (implementer): `join` in `src/quote.rs` quotes only the value of each `NAME=value` before the command. `run` and `submit` both build their line there (`queue` in `src/cmd.rs`),
  the only caller; `status`, `log` and the saved results show that same line, now `A='x y' CMD`.
  - A program whose own name contains `=`: if the name has the form `NAME=value`, needs quoting and has arguments after it, it was started by its name before. Now it is taken for a variable, and
    needs its path: `./A=x\ y` still starts it. `A=1`, which needs no quoting, was taken for a variable before too. A name such as `a-b=x y` is no valid variable and is quoted as before.
  - If no command follows, everything is quoted as before. Else `qrun run -- 'A=1 make'` would set `A`, run nothing and end with exit 0. Now as before: exit 127. `qrun run -- A=1` still ends
    with exit 0. Decision: `docs/decisions/2026-12-29-a-variable-counts-only-before-a-command.md`.
  - An empty value stays `A=`, so its line is the same as before.
  - Texts: `docs/features/run.md` changed. `docs/using.md`, `src/instructions.md` and the README say `qrun run -- MODE=new CMD`, which now holds for every value; no change. The fourth criterion
    does not apply, as the change was made.
  - Without the change: `cargo test --test integration -- variable a_whole_command arguments_survive an_argument`: 5 passed, `a_variable_in_front_of_the_command_can_have_any_value` failed with
    `QRUN_TEST_A=x y: command not found`, exit 127. The two other new integration tests pass without it: they guard what must not change.
  - macOS: `scripts/q run -g heavy -- gtimeout 600 cargo test`: task 1333, exit 0, `tests/integration.rs` 267 passed, 0 failed.
    `cargo clippy --all-targets -- -D warnings && cargo fmt --check`: exit 0.
  - Linux: `scripts/q run -g heavy -- orb -m qrun-linux bash -lc 'cd ~/vsp && cargo clippy --all-targets -- -D warnings && timeout 600 cargo test'`: task 1334, exit 0,
    `tests/integration.rs` 272 passed, 0 failed.
  - Both ran on 2b997d2; after it only this file changed.
- 2026-12-29 (implementer): approved by the review with one change, a sentence in "Why" of the decision, now added. The rest that the review names: `qrun run -- 'A=1 true' true`, a whole line plus a further argument, was exit 127 and now ends with exit 0.
- 2026-12-29: closed by the merger. Merged: only the value of a variable in front of the command is quoted. Review: approve with changes, the change made. The fourth criterion ("If it is decided not to do this") does not
  apply, so it is left unticked. Evidence on the stack (a74629a): `cargo build`, clippy and fmt exit 0; Mac task 1349 (group `qrun-mac`) and Linux task 1350 (group `qrun-linux`), `cargo test`, both exit 0.
