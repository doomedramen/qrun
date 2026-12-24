# Goals

The tool is called **qrun** (crate, binary and project). It was called agentq up to
v0.1.0 ([decision](decisions/2026-12-24-rename-to-qrun.md)).

## What qrun is

A small CLI that lets AI coding agents (and people) queue heavy jobs on one machine
with very little token use. It is a thin layer over
[pueue](https://github.com/Nukesor/pueue), which is built in: pueue does the queueing
and runs the jobs, qrun adds terse output, queue-wait versus run-time accounting, dedupe
and log files. One binary, nothing else to install
([decision](decisions/2026-12-24-built-in-daemon.md)).

## The goal

qrun becomes the standard way for AI agents to run tasks that must not overlap. The
motivating case: several agents run a benchmark at the same time and each gets back
bad or inaccurate results. With qrun the runs happen one after another and every
result is trustworthy. (The human's words, 2026-12-24.)

## Where it is going

Chosen by the human on 2026-12-24
([decision](decisions/2026-12-24-harden-then-release.md)):

1. **Harden** what exists: edge cases, a test for every command, behaviour confirmed
   and written down.
2. **Release** it for other people to install and use.

## Who uses it

- AI coding agents sharing one machine, through the instructions block in the README.
- The people who run those agents: first the author on this machine, then anyone who
  installs the released tool.

## Priority order

Chosen by the human on 2026-12-24
([decision](decisions/2026-12-24-priority-order.md)). When two good things conflict,
the higher one wins.

1. **Correctness**: the right exit code, no lost job, no doubled job, jobs in one
   group never overlap beyond the group's limit.
2. **Small output**: as few tokens as an agent needs.
3. **Simplicity**: stay a thin layer over pueue; least code.
4. **Ease of install and use for others.**
5. **New features.**

## Supported

- macOS and Linux.
- pueue is built in at a pinned version. An installed pueue is neither needed nor used.
- Licence: MIT.

## Quality bar

Chosen by the human on 2026-12-24.

- **A test per behaviour.** Every behaviour a feature doc states has a test: a unit
  test where it is pure logic, an integration test against a real daemon, private to
  the test, where it is not. A bug fix lands with a test that failed before the fix.
  A failure that cannot be provoked on a real daemon (a refused request, a race) is
  decided in a function of its own that takes the daemon's answer, and that function is
  unit-tested.
- The checks in `.loop/config.toml` (build, test, clippy with warnings as errors,
  `cargo fmt --check`) pass.

### Must never happen

An agent that finds one of these treats it as a blocker and files a ticket at the top
priority.

- **Wrong exit code**: `run` or `wait` exits 0 for a job that failed, or non-zero for
  one that passed.
- **Lost or doubled job**: a queued job silently disappears, or the same request runs
  twice.
- **Overlap past the limit**: more jobs of one group run at once than its limit.
- **Unbounded output**: a command prints more than its documented, bounded output
  (the whole log is printed only by `log --print`).
