---
title: Tell every agent in the block that its build disturbs a benchmark, and to compare versions in turns
status: in-progress
milestone: 3. Released
priority: P1
area: docs
created: 2026-12-27
raised-by: agent
owner: loop-implementer
branch: 2026-12-27-block-says-a-build-disturbs-a-benchmark
rejections: 0
---

## Problem

The block for agents (`src/instructions.md`, the same text in the README under "For agents") says "Compile outside the queue" to everyone, and
"where results matter, queue builds too" only under "Benchmarks". The build that disturbs a benchmark is mostly another agent's, which does not
apply that line to itself. One `cargo build --release` made a queued benchmark take 1.3 to 2.2 times as long. The block also says "Compare
versions in one job", which is not enough: the same program became 1.5 times as fast within one job of three minutes.

The human decided on 2026-12-27 to add both pieces before the release
(`docs/decisions/2026-12-27-agents-hear-that-their-build-disturbs-others.md`). The block is built into the program, so a released version keeps the old text.

## Acceptance criteria

- [ ] The block says: compile outside the queue, but inside it if anyone on this machine benchmarks, with the reason in a few words.
- [ ] It says: compare versions in one job and in turns (A B A B).
- [ ] The lines on compiling and on benchmarks do not contradict each other, and neither repeats the other.
- [ ] The example commands stay right: `cargo test --release --no-run` and the job after it use the same profile and target.
- [ ] The block grows by at most about 150 bytes (3306 before, `wc -c src/instructions.md`), less where words can go without losing a fact. The log has both numbers.
- [ ] The README and `src/instructions.md` hold the same text: `cargo test --test docs` passes.
- [ ] Nothing in `docs/features/` says otherwise.

## Notes

- `docs/research/2026-12-27-a-build-beside-the-benchmark.md`, parts 1 and 2. Part 3 says what the CPU time in the same line does not show.
- `hyperfine A B` finishes all runs of A before it starts B, so it does not take turns by itself.
- `2026-12-26-readme-for-a-newcomer.md` waits for this ticket.

## Log

- 2026-12-27: filed by the research turn on benchmark isolation, after the human's decision.
