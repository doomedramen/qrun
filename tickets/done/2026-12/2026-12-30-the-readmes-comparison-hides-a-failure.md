---
title: Mend the README's example of a comparison, and say in the docs for users what `ran` cannot measure
status: done
milestone: 3. Released
priority: P2
area: docs
created: 2026-12-30
raised-by: agent
owner: loop-implementer
branch: 2026-12-30-the-readmes-comparison-hides-a-failure
rejections: 0
---

## Problem

`README.md`, "Benchmarks you can trust", shows how to compare two versions: `qrun run -- sh -c 'for i in 1 2 3; do ./old; ./new; done'`. In turns and in one job is right. The rest
leads to wrong numbers (measured in `docs/research/2026-12-30-the-readmes-own-comparison.md`):

1. If `./old` fails each time or does not exist, the job ends with `ok (exit 0)`: the exit code of a loop is that of its last command. A version that crashes looks fast.
2. No time is printed unless the programs do it. The agent has only `ran`, for all runs together.
3. Three rounds are too few. On a busy Mac the same program compared with itself differed by more than 5 % in 24 of 40 such comparisons (mean of the clock).
4. `ran` moves in steps of 0.3 s: jobs of 1.15 s and 1.20 s showed `1.2s` and `1.5s`. The README calls it "the time of the job". Only `docs/features/run.md`, which users do not read, says that it is up to 0.3 s too long.
5. The section says "qrun keeps queued jobs apart". That holds within one group; jobs in two groups run at the same time.
6. It names only hyperfine as a tool that does not take turns. Criterion compares with an earlier run, so it has the same weakness.

## Acceptance criteria

- [x] The example in the README fails if a version fails, prints a time for each run, and makes 10 rounds. Tried on macOS:
      `qrun run -- sh -ec 'for i in 1 2 3 4 5 6 7 8 9 10; do /usr/bin/time -p ./old; /usr/bin/time -p ./new; done >/dev/null'`.
- [x] The example was run with two programs that work (all rounds are in the output, without `--tail`) and with a first one that fails (not `ok`), on macOS and on Linux. On Ubuntu and Debian
      `/usr/bin/time` needs the package `time`; the README says so in a few words or links to the line in `docs/agents.md`.
- [x] The section says that queued jobs are kept apart within one group, and names Criterion's comparison with an earlier run beside `hyperfine A B`.
- [x] `docs/using.md` says that `ran` is up to 0.3 s too long, more on a busy machine, and that short things are timed inside the job. The README does not contradict it.
- [x] The section of the README grows by at most 4 lines. The block for agents (`src/instructions.md`) is not changed.
- [x] `cargo test --test docs` passes.

## Notes

- Best done before `2026-12-26-publish-the-first-release.md`: the README is also the page on crates.io, and that of a published version stays as it is.
- 10 rounds of two versions with `time -p` are 60 lines, exactly what `run` prints. A label before each run would push the first rounds out.
- `docs/using.md` is also touched by `2026-12-29-what-the-docs-for-users-leave-out.md`, in another paragraph.

## Log

- 2026-12-30: filed from research turn 148.
- 2026-12-30, implementer: `README.md` and `docs/using.md`, words only.
  - The line differs from the one in the first criterion: `qrun run -- bash -ec 'for i in {1..10}; do time -p ./old; time -p ./new; done >/dev/null'`. `time` is a word of bash
    itself, so Ubuntu and Debian need no package, and the README says nothing about one. It needs bash, which a small system such as Alpine may not have.
  - Tried as it stands in the README, called from zsh, bash and sh, each with a `QRUN_HOME` of its own; `good` sleeps 0.1 s and prints a line, `bad` ends with 3. The same in all three shells:

    | `./old`, `./new` | macOS (bash 3.2, installed qrun) | Ubuntu 24.04 (bash 5.2, built from `main` 642a12d) |
    |---|---|---|
    | good, good | `ok (exit 0)`, 60 lines, 20 times | the same |
    | bad, good | `failed (exit 3)`, no output | `failed (exit 3)`, 1 time |
    | good, bad | `failed (exit 3)`, 1 time | `failed (exit 3)`, 2 times |
    | missing, good | `failed (exit 1)`, `No such file or directory` | `failed (exit 127)`, the same message |

    2 to 3 s for each call with two good programs, at most 1 s for the others.
  - What the programs print to stderr stays in the output and can push the first rounds out of the 60 lines; they are in the log.
  - The section grew by 4 lines. In the list at the top, `ran` is now "roughly the time of the job". `src/instructions.md` is unchanged.
  - `CARGO_BUILD_JOBS=2 cargo test --locked --test docs`: 5 passed in 1.0 s, 82 s with the build. No full suite: no code changed.
- 2026-12-30, implementer: from the review: the README also says that `./old` comes first, and to run each version alone to see which one failed and why, because `>/dev/null` hides
  errors printed to stdout. `cargo test --locked --test docs`: 5 passed.
- 2026-12-30: closed by the merger. The README's comparison of two versions stops at a failure and prints a time for each run, and the docs for users say what `ran` cannot measure. Review: approved. Checks on the top of the stack it was landed in are in the merger's entry below, or in its report.
- 2026-12-30: merger, checks on the top of the stack of three branches (c0f046b). macOS: build (10 s), clippy (60 s) and fmt (under 1 s) pass; `scripts/q run -g qrun-mac -- gtimeout 600 cargo test --no-fail-fast` 501 passed, 0 failed, ran 2m24s after 0.2 s of waiting. Linux (`qrun-linux`): clippy (58 s), and `cargo test --no-fail-fast` 506 passed, 0 failed (143 s; job ran 3m23s with clippy, after 0.2 s of waiting).
