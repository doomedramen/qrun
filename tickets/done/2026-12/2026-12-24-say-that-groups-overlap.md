---
title: Say in the docs that jobs of different groups run at the same time
status: done
milestone: 3. Released
priority: P1
area: docs
created: 2026-12-24
raised-by: agent
owner: loop-implementer
branch: 2026-12-24-say-that-groups-overlap
rejections: 0
blocked-by: 2026-12-24-instructions-true-in-each-harness.md
---

## Problem

A group's limit counts only the jobs of that group, so a job in `gpu` or `cpu` runs beside one in `heavy`.
Nothing says so. `docs/features/groups.md` does not mention it. The README says that heavy jobs "run one at
a time (or as many as the group allows)", its block for agents says "so jobs run one at a time", and its
example config has two groups. A reader who gives benchmarks a group of their own expects them to be
undisturbed, which is what qrun is for (`docs/goals.md`, "The goal"), and gets results that are wrong.

Evidence: `docs/research/2026-12-24-benchmark-isolation.md`, part 1.

## Acceptance criteria

- [x] `docs/features/groups.md` states that groups do not hold each other up, and names a test that shows
      two groups with limit 1 running a job each at the same time.
- [x] The README, under "Groups", says it in a sentence, with what follows from it: jobs that must not
      disturb each other belong in the same group.
- [x] The block for agents no longer promises more than "one at a time in each group". It does not get
      longer by more than a line.

## Notes

- Behaviour does not change. The human turned down an exclusive group on 2026-12-26 (`docs/knowledge.md`, "Rejected").
- `2026-12-24-instructions-true-in-each-harness.md` edits the same block and comes first.

## Log

- 2026-12-24: filed from the research turn on benchmark isolation.
- 2026-12-26: P1 while preparing milestone 3: the README is published with the crate and cannot be changed there, and this sentence is about what
  qrun is for. It comes before `2026-12-26-print-the-instructions-block.md`, which moves the block into a file.
- 2026-12-26: done, only docs changed. `docs/features/groups.md` has the rule and names the test, which was there already:
  `of_two_jobs_that_wait_for_each_others_group_the_second_is_refused` in `tests/integration.rs`. Its groups `test` and `gpu` have limit 1,
  and it writes the file that the first job waits for only after both jobs were seen `Running`, so they do overlap.
  README: the first list says "in each group", "Groups" says that groups run side by side and what follows.
  The block no longer said "one at a time", but "all agents here share one queue", with `-g` left out. It now says what `-g GROUP` does and
  that jobs which must not disturb each other share a group. One line longer (32 to 33), 2512 to 2647 characters; no rule removed.
- 2026-12-26: checks: `cargo build`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check` exit 0;
  `scripts/q run -g heavy -- cargo test`: `qrun: task 840 ok (exit 0), waited 0.1s, ran 1m23s`. After it only this log changed.
- 2026-12-26: both changes from the review made. README "Groups" and `docs/features/groups.md`: the same group, "one with a limit of 1", because
  two jobs of `cpu = 2` run at once. Block: "as they do without `-g`" was cryptic; it now says that `-g GROUP` does not keep a benchmark
  undisturbed, and to leave `-g` out for that. Still 33 lines, now 2639 characters. `cargo test --test docs`: exit 0, `test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.47s`.
  The full suite was not run again; the merger runs it.
- 2026-12-27: merged and closed. Changed (docs only): README and `docs/features/groups.md` say that jobs of different groups run at the same
  time, and the block for agents says what `-g GROUP` does. Review: approved with changes, both made on the branch.
  After the rebase onto main: `cargo build`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check`, `cargo test --no-run` exit 0;
  `scripts/q run -g heavy -- cargo test`: `qrun: task 845 ok (exit 0), waited 13m35s, ran 1m19s`.
