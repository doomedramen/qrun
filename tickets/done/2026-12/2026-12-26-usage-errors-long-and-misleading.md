---
title: Keep a usage error short, and drop its tip that queues a wrong job
status: done
milestone: 2. Hardened
priority: P1
area: cli
created: 2026-12-26
raised-by: agent
owner: loop-implementer
branch: 2026-12-26-usage-errors-long-and-misleading
rejections: 0
---

## Problem

A usage error is printed as clap makes it (`main` in `src/main.rs`; `docs/architecture.md` says that its text is
clap's). Two things are wrong with that text:

1. It repeats the wrong argument whole. `qrun run "$SCRIPT"`, a forgotten `--` before a command that is one long string, printed
   20,810 bytes for a script of 20,698 characters; `qrun wait "$SCRIPT"` 20,801. Lines in the argument are printed as lines.
   `docs/goals.md` lists unbounded output under "Must never happen", which is why this is P1. The harm is small: the text is what
   the agent has just written itself.
2. For an unknown option it gives a tip that is wrong here. `qrun submit --tail 5 -- true` answers
   `tip: to pass '--tail' as a value, use '-- --tail'`. `qrun submit -- --tail 5 -- true` then queues a job that waits for its turn and
   fails with exit 2. For `wait` the tip leads to another usage error.

Evidence: `docs/research/2026-12-26-a-day-with-only-the-readme.md`, parts 1 and 2.

## Acceptance criteria

- [x] No usage error prints more than a bounded amount, whatever the arguments are; `docs/features/run.md`, "Errors", states the
      bound. The argument is cut as commands are elsewhere, and its newlines do not make new lines.
- [x] No usage error advises `-- --OPTION`. The usage line stays, because it shows where the `--` belongs.
- [x] `-g NAME` and `-C DIR` with a very long value are looked at too: their lines repeat it whole (3,031 and 3,055 bytes for 3,000
      characters). They are bounded, or the log says why not.
- [x] Exit code 125 and an empty stdout as before; `--help` and `--version` unchanged.
- [x] Tests that failed before: a long argument without `--`, one with newlines, `wait` with a long word, an unknown option.
- [x] `docs/architecture.md` ("whose text is clap's") still holds or is changed.

## Notes

The error of clap can be taken apart (`Error::kind`, `Error::context`, `Error::remove`) or its text cut after `render`.
The first line and the usage line are what helps an agent. Not looked at more closely.

## Log

- 2026-12-26: filed from the research turn on using qrun as an agent.
- 2026-12-26 (implementer): done. `short_usage_error` in `src/main.rs` changes the error of clap before it is printed: each
  argument that it repeats goes through `short_command`, which cuts commands everywhere else (60 characters, one line), and the tip
  `to pass '--x' as a value, use '-- --x'` is left out. The tips `a similar argument exists`, `'run --tail' exists` and
  `remove the '--' before it` are right and stay.
  - The bound is 500 bytes. The most that was seen in trials is 351, for an argument of four-byte characters. `qrun` alone prints its
    help (587 bytes, always the same), as before. clap also puts the name the program was called by into the usage line; it is now
    always `qrun`, so a copy such as `qrun-previous` also calls itself `qrun` there and in its help.
  - Control characters in an argument become spaces. Without that, an `ESC ]` can hide the usage line.
  - `-g` with a long name is no error: the job is queued, and the 3,031 bytes were the `queued task` note. The name is cut to 60
    characters there and in the refusal inside a job. `-C`: `bad directory` had printed newlines as lines. It is now one line, cut
    to 1,024 characters and not to 60, because worktree paths are often longer than 60 and differ at the end.
  - `--help`, `--version`, `run --help`, `help wait` and `qrun` alone: same bytes (`shasum`) from the build of `main` and this one.
  - Tests: `scripts/q run -g heavy -- sh job.sh`, task 647, a script that ran two things. First the new tests on the code of `main`
    (`713d7a7`), `cargo test --test integration -- a_usage_error a_long_group`: the three new ones failed, `a_usage_error_exits_125`
    passed. Then `cargo test` here: exit 0, 106 + 2 + 219 + 4 passed, none failed.
  - That run was before the rebase onto `a53e883`, which had no conflict. After it: `cargo build`, `cargo clippy --all-targets --
    -D warnings`, `cargo fmt --check` and `cargo test --no-run`, exit 0. The suite was not run again on the rebased code, nor on Linux.
- 2026-12-26 (merger): the log above says the most seen was 351 bytes; the reviewer saw 418, or 484 with forced colour, within
  the stated 500.
- 2026-12-26 (merger): closed. A usage error is now short and no longer advises `-- --OPTION`. The reviewer approved `accc344`
  without follow-ups. After the rebase onto `9b3ec43`: `cargo build`, `cargo clippy --all-targets -- -D warnings`,
  `cargo fmt --check` and `cargo test --no-run`, exit 0; `scripts/q run -g heavy -- cargo test`, task 662, exit 0.
