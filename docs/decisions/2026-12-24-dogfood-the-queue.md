# The loop queues its heavy commands through the project's own qrun when it works

| Field | Value |
|---|---|
| Date | 2026-12-24 |
| Made by | human |
| Ticket | 2026-12-24-dogfood-queue-wrapper.md |
| Status | accepted |

## Decision

The human: "ideally we should dogfood, if the current qrun is working, use it, else
use the globally installed version."

Detail decided by an agent from that, for the human to review:

- "The current qrun" is the release build of `main` in the main checkout
  (`target/release/qrun`), not the build of a ticket's worktree: `main` has passed the
  checks, a worktree in the middle of a ticket has not.
- "Working" means the binary exists and `qrun --version` exits 0.
- "The globally installed version" is `qrun` on `PATH`, else `agentq` on `PATH`.
- The choice is made by a wrapper, `scripts/q`, on every call. `QRUN_DOGFOOD=0` forces
  the installed tool.

## Why

Using the tool for real work is the fastest way to find what is wrong with it, and
the loop is exactly the use it is built for (several agents, heavy jobs, one machine).

## Alternatives considered

- The worktree's own build: a half-finished ticket would break its own test runs.
- Always the installed tool (the state before this decision): no dogfooding.

## Consequences

The built and the installed tool share one pueue group, so heavy jobs still never
overlap. They keep separate log directories while the installed tool is still agentq,
so a job queued by one and collected by the other can end in exit 125 for the second;
this goes away once the human installs `qrun`. A bug in `main`'s qrun can disturb the
loop's own checks; `.loop/local.md` says what to do then.
