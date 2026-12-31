# The loop queues its heavy commands through the project's own qrun when it works

| Field | Value |
|---|---|
| Date | 2026-12-24 |
| Made by | human |
| Ticket | 2026-12-24-dogfood-queue-wrapper.md |
| Status | accepted; that heavy jobs of the loop never overlap with those of other projects ("Consequences") is changed by 2026-12-31-the-loop-has-queue-groups-of-its-own-and-lands-in-stacks.md: full suites run in groups of their own, beside them |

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

qrun has a daemon of its own ([built-in daemon](2026-12-24-built-in-daemon.md)) that does
not know about jobs in agentq's queue. Until every project on the machine uses qrun,
`scripts/q` therefore runs the built qrun inside agentq's queue, so that heavy jobs still
never overlap. When `agentq` is no longer installed, the outer queue goes, and the built
and the installed `qrun` share one daemon. A bug in `main`'s qrun can disturb the loop's own
checks; `.loop/local.md` says what to do then.
