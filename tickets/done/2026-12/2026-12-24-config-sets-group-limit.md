---
title: Make the config file set a group's limit on every queueing command
status: done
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

- [x] After the limit of an existing group is changed in the config file, the next
      `run` or `submit` in that group (also one that attaches by dedupe) leaves pueue's
      limit for that group equal to the file's value. Integration test, using a
      private group.
- [x] A group not in the file is set to 1, also when pueue had another limit.
- [x] Nothing is printed when a limit is set or changed.
- [x] If the limit cannot be set, the command prints one line, exits 125, and has
      queued nothing.
- [x] A limit that does not fit in 32 bits is rejected with the existing
      `qrun: bad config: group NAME needs an integer limit >= 1` message. Unit test.
- [x] A limit too big for the TOML parser (`gpu = 99999999999999999999`, which now prints
      `line 2: number too large to fit in target type`) and `docs/features/groups.md`,
      which calls any limit over 32 bits a bad limit with the message above, agree: fix
      the code or the doc.
- [x] Each new test fails on the commit before the change; the log names the command
      that showed it.
- [x] The "Groups" section of `README.md` matches `docs/features/groups.md`, and the
      "Not yet built" note is removed from that doc.

## Notes

`2026-12-24-typed-pueue-client.md` rewrites `src/pueue.rs` first; names given here may
have changed.

`docs/features/groups.md`, `docs/decisions/2026-12-24-cancelled-exit-130.md`,
`docs/decisions/2026-12-24-milestone-1-details.md`. Lowering a limit must not kill or
pause running tasks.

## Log

- 2026-12-24: filed.
- 2026-12-24 (implementer): built. `Client::set_limit` (was `ensure_group`) makes the daemon's limit
  equal to the config's each time `run` or `submit` queues or attaches, before anything is queued.
  - Found on the way: jobs that a stopped daemon left queued sit in a paused group, and the
    next command resumed it under the old limit. `daemon::ensure_with_limit` now sets the
    limit first when `run` or `submit` finds its own group paused.
  - Number beyond 64 bits: the doc was changed, not the code
    (`docs/decisions/2026-12-24-limit-beyond-64-bits.md`, agent-made).
  - New tests on the unchanged `src/` (only the tests added):
    `agentq run -g heavy -- sh -c "cargo test --lib a_limit_has_32_bits; cargo test --test integration limit"`:
    all five fail: `a_limit_has_32_bits` (limit wrapped to 0),
    `the_config_sets_the_limit_of_an_existing_group`,
    `a_group_that_is_not_in_the_config_gets_limit_1`,
    `a_limit_that_cannot_be_set_is_one_line_and_queues_nothing`,
    `a_limit_is_set_before_a_paused_group_goes_on`. The last one also fails with only the
    limit before the resume taken out (`mkdir: ... File exists`, the two jobs overlap).
  - Checks: `cargo build`, `cargo clippy --all-targets -- -D warnings && cargo fmt --check`: exit 0.
    `agentq run -g heavy -- cargo test`: exit 0, integration 58 passed, first run.
    `cargo run -- status` with a private `QRUN_HOME`: exit 0; its daemon was stopped.
- 2026-12-24: merged. The config file now sets a group's limit on every queueing command. Review verdict: approve with changes. Follow-up from the review: `status`, `wait` and a `run` in another group still let a group's jobs go on under the limit the stopped daemon had, so two jobs can overlap after the limit was lowered in the config file. Added as a criterion to 2026-12-24-daemon-crash-overlap.md. The reviewer did not rerun the new tests against the old source; that they fail there rests on the implementer's log. After rebase on `main`: `cargo build` ok; `agentq run -g heavy -- cargo test` exit 0, 62 passed; `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check` exit 0.
