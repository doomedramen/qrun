---
title: Say in the docs that jobs of different groups run at the same time
status: in-progress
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

- [ ] `docs/features/groups.md` states that groups do not hold each other up, and names a test that shows
      two groups with limit 1 running a job each at the same time.
- [ ] The README, under "Groups", says it in a sentence, with what follows from it: jobs that must not
      disturb each other belong in the same group.
- [ ] The block for agents no longer promises more than "one at a time in each group". It does not get
      longer by more than a line.

## Notes

- Behaviour does not change. The human turned down an exclusive group on 2026-12-26 (`docs/knowledge.md`, "Rejected").
- `2026-12-24-instructions-true-in-each-harness.md` edits the same block and comes first.

## Log

- 2026-12-24: filed from the research turn on benchmark isolation.
- 2026-12-26: P1 while preparing milestone 3: the README is published with the crate and cannot be changed there, and this sentence is about what
  qrun is for. It comes before `2026-12-26-print-the-instructions-block.md`, which moves the block into a file.
