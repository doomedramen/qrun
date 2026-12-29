---
title: Print the text of a line when only a code for the terminal comes after its carriage return
status: done
milestone: 3. Released
priority: P2
area: cli
created: 2026-12-29
raised-by: agent
owner: loop-implementer
branch: 2026-12-29-a-colour-code-after-a-carriage-return-hides-the-line
rejections: 0
---

## Problem

`qrun run -- sh -c 'printf "FAILED x\r\033[0m\n"'` prints a line without `FAILED x`. A terminal still shows the text, because nothing was written over it. The header does not say that something is missing; the saved log has it.

Coloured output about files with Windows line ends looks like this. Found by two hunters, 9 of 9:

- `qrun run -- git diff --color=always` with a CRLF file: the added lines are empty in the report.
- `qrun run -- rg --color=always 'bar.*' FILE` on a CRLF file: the match is an empty line.

`Line::add` in `src/tail.rs` begins a new line for every piece after a `\r` that is not empty, also for one that holds only codes. `docs/features/run.md` promises "only the last text written over it", and here no text was. It takes a program that is told to
colour, since a job has no terminal.

## Acceptance criteria

- [x] The older text goes only when text comes after the `\r`, or a code that erases the line (`ESC [ K`, `ESC [ 2 K`). `error\r ESC[K` is blank, as on a terminal and as today. GNU `grep --color=always` writes `ESC[K`.
- [x] A code that is split between two pieces that are read is handled the same.
- [x] The rules for colours that an overwritten line takes back still hold (`docs/decisions/2026-12-24-an-overwritten-line-takes-back-colours.md`), and memory stays bounded for 100 MB of `\r` progress.
- [x] Tests for the three cases above, which fail without the change, and a sentence in `docs/features/run.md`, "Output".

## Notes

- Only `src/tail.rs`; no other ticket touches it.

## Log

- 2026-12-29: filed from the bug hunt before the first release (`docs/research/2026-12-29-bug-hunt-before-the-first-release.md`).
- 2026-12-29 (implementer): `Line` in `src/tail.rs` holds the codes that come after a `\r`. Text, or a code that erases the line, begins the
  line anew with them; at the end of the line they are printed after the old text. `ESC [ J` counts as `ESC [ K` does
  ([decision](../../docs/decisions/2026-12-29-codes-alone-overwrite-nothing.md)). Docs: `docs/features/run.md`, "Output".
  - Tests: four new ones in `src/tail.rs` (codes alone, a code that erases, codes split between two pieces, the bound on what is
    held) and `a_colour_code_after_a_carriage_return_hides_no_text` in `tests/integration.rs`. With the old rule put back (any
    character after `\r` begins the line anew) all five fail and the ten older tests of `tail.rs` pass.
  - `cargo test --lib tail::` 14 passed; `cargo test --test integration --` with the 8 tests on the output of a job, 8 passed;
    `cargo test --test docs` 5 passed; `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check` clean. The full suite
    was not run, as the brief asked, because the machine was busy: it is left to the merger.
  - Real output, `qrun` of `main` against this branch, on macOS: the added line of `git diff --color=always` and the match of
    `rg --color=always` on a CRLF file were empty and now have their text; a progress bar that ends with `\r ESC[0m` was empty and is
    now there once, at 100%; GNU `grep` and `cargo build` with its progress bar print the same as before.
  - 100 MB of `\r ESC[32m50% ESC[0m`, and of `\r ESC[0m`: `qrun run` had at most 12.6 MB resident (a debug build; the release build
    of `main` 8.2 MB).
- 2026-12-29 (review of 0980d7c): approve with changes, words only: the status of the decision is `to review`, and `docs/features/run.md`,
  "Works when", names the five new tests. Both done. What the reviewer measured, a release build of `main` against one of the
  branch, with saved logs of 100 MB:

  | Log | User CPU, `main` | User CPU, branch |
  |---|---|---|
  | bars with `\r` | 3.2 s | 3.9 s |
  | coloured bars | 2.9 s | 3.1 s |
  | only `\r ESC[0m` | 2.7 s | 0.9 s |
  | one long line | 0.74 s | 0.89 s |
  | one long line full of codes (the worst) | 0.61 s | 0.88 s |
  | ordinary lines | 3.1 s | 3.3 s |

  Peak memory was 7.3 to 8.3 MB for both. 6,000 random lines against a model in Python showed no difference.
- 2026-12-29, closed by the merger: a line keeps its text when only codes follow its carriage return. Review: approved with changes, made. On top of the stack of seven branches: `cargo build`, `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check` exit 0; `gtimeout 600 cargo test --no-fail-fast` on macOS 465 passed, 0 failed (task 1424); `timeout 600 cargo test --no-fail-fast` on Linux 467 passed, 0 failed, clippy exit 0 (task 1423).
