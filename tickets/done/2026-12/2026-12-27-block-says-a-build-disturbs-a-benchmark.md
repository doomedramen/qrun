---
title: Tell every agent in the block that its build disturbs a benchmark, and to compare versions in turns
status: done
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

- [x] The block says: compile outside the queue, but inside it if anyone on this machine benchmarks, with the reason in a few words.
- [x] It says: compare versions in one job and in turns (A B A B).
- [x] The lines on compiling and on benchmarks do not contradict each other, and neither repeats the other.
- [x] The example commands stay right: `cargo test --release --no-run` and the job after it use the same profile and target.
- [x] The block grows by at most about 150 bytes (3306 before, `wc -c src/instructions.md`), less where words can go without losing a fact. The log has both numbers.
- [x] The README and `src/instructions.md` hold the same text: `cargo test --test docs` passes.
- [x] Nothing in `docs/features/` says otherwise.

## Notes

- `docs/research/2026-12-27-a-build-beside-the-benchmark.md`, parts 1 and 2. Part 3 says what the CPU time in the same line does not show.
- `hyperfine A B` finishes all runs of A before it starts B, so it does not take turns by itself.
- `2026-12-26-readme-for-a-newcomer.md` waits for this ticket.

## Log

- 2026-12-27: filed by the research turn on benchmark isolation, after the human's decision.
- 2026-12-28: implemented (85f75ca), words only. The block went from 3306 to 3398 bytes (`wc -c src/instructions.md`), 92 more, with the review's shorter wording.
  - The exception now stands in the item on compiling, after the example, because the example shows a build outside the queue. The item on
    benchmarks no longer speaks of builds. "The benchmark's group", because a queued build in another group runs beside the benchmark all the same.
  - How an agent can tell whether anyone benchmarks: left as the human decided it. `qrun status` lists only what is queued or running now, and a
    repeated call prints only counts, so a benchmark that is queued during the build would be missed. Naming it would also invite polling.
  - `hyperfine A B` does not take turns: not said in the block, because the decision names two pieces and this would be a third.
  - Docs: nothing in `docs/features/` speaks of builds outside the queue or of comparing versions (searched for "compil", "build", "disturb").
    `docs/features/groups.md` agrees. The one-line summary of the block in `docs/knowledge.md` now names the exception.
  - Tried with a `QRUN_HOME` of its own and a small new crate: `cargo test --release --no-run`, then `qrun run -- cargo test --release`: ok, and the
    job compiled nothing. The same build through `qrun run --`, then the job: ok, again nothing compiled in the second one.
    `qrun run -- /usr/bin/time -p sleep 0.2` printed `real 0.20`; a script with A B A B ran in turns in one job. The trial daemon is stopped.
  - Checks: `cargo build`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check`: exit 0. `cargo test --test docs`: 5 passed.
  - Suite on macOS, on 85f75ca: `scripts/q run -g heavy -- gtimeout 600 cargo test`: job 1221, `ok (exit 0), waited 39m41s, ran 1m31s`, no test
    failed. Linux was not run here; that is left to the merger.
- 2026-12-28: merged and done. Review approved, with its one wording point made (b45aace). The block says that a build outside the queue slows a benchmark, and to compare versions in one job and in turns. On the stack with the install script (a75ff01): `gtimeout 600 cargo test` on macOS exit 0 (task 1232); `cargo clippy --all-targets -- -D warnings` and `timeout 600 cargo test` on Linux (`qrun-linux`) exit 0 (task 1231); `cargo build`, clippy, `cargo fmt --check`, `cargo test --no-run` exit 0.
