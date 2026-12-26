---
title: Keep a usage error short, and drop its tip that queues a wrong job
status: in-progress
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

- [ ] No usage error prints more than a bounded amount, whatever the arguments are; `docs/features/run.md`, "Errors", states the
      bound. The argument is cut as commands are elsewhere, and its newlines do not make new lines.
- [ ] No usage error advises `-- --OPTION`. The usage line stays, because it shows where the `--` belongs.
- [ ] `-g NAME` and `-C DIR` with a very long value are looked at too: their lines repeat it whole (3,031 and 3,055 bytes for 3,000
      characters). They are bounded, or the log says why not.
- [ ] Exit code 125 and an empty stdout as before; `--help` and `--version` unchanged.
- [ ] Tests that failed before: a long argument without `--`, one with newlines, `wait` with a long word, an unknown option.
- [ ] `docs/architecture.md` ("whose text is clap's") still holds or is changed.

## Notes

The error of clap can be taken apart (`Error::kind`, `Error::context`, `Error::remove`) or its text cut after `render`.
The first line and the usage line are what helps an agent. Not looked at more closely.

## Log

- 2026-12-26: filed from the research turn on using qrun as an agent.
