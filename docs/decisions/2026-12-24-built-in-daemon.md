# qrun carries its own pueue daemon

| Field | Value |
|---|---|
| Date | 2026-12-24 |
| Made by | human |
| Ticket | 2026-12-24-prove-built-in-daemon.md, 2026-12-24-built-in-daemon.md, 2026-12-24-typed-pueue-client.md, 2026-12-24-daemon-reduced-priority.md |
| Status | accepted |

## Decision

Asked "Should qrun carry its own pueue daemon, built right after the rename?", the
human answered: "Yes, build it in".

- pueue's daemon is compiled into `qrun` from the `pueue` crate, at an exactly pinned
  version. People install one binary. The programs `pueue` and `pueued` are not needed.
- The daemon is private to qrun: its own config, socket and state. A pueue the user
  already has is neither used nor changed.
- qrun starts it by itself, through the operating system, so that jobs run at the
  priority of ordinary work and outside any sandbox of the agent that called first.
- It is built in milestone 1, right after the rename, so that the other tickets are
  written against the final base.

Detail decided by an agent from that, for the human to review:
[daemon](../features/daemon.md) and [architecture](../architecture.md).

## Why

The human asked whether replacing a Homebrew service by hand was "the ideal way, esp'
if other people will use qrun". It was not: every macOS user would have to do it, it
changes the service of people who use pueue for themselves, and Debian and Ubuntu have
no pueue package. A private daemon also serves priority 1 in [goals](../goals.md): it
cannot be throttled by how somebody set up pueue, nor emptied by a stray `pueue clean`.

## Alternatives considered

- A shipped LaunchAgent, README steps and a warning (the agent-made part of
  [stay on pueue](2026-12-24-stay-on-pueue.md)): not taken, see above.
- A private daemon started from an installed `pueued`: pueue must still be installed.
- A scheduler of our own: not needed; pueue still does the scheduling.

## Consequences

- Replaces two earlier choices of the same day: support for an installed pueue 4.0.0
  and newer with a version check, and "self-setup of pueue" in the release milestone.
- The binary grows by roughly the 6 MB of `pueued`, builds are slower, and the daemon
  brings in tokio. pueue exports its daemon function mainly for its own tests and
  promises no stability, hence the exact pin.
- qrun's queue does not know about jobs in a plain pueue or agentq queue. On the
  author's Mac all projects have to move from agentq to qrun together; until then the
  loop runs qrun inside agentq's queue ([dogfood](2026-12-24-dogfood-the-queue.md)).
- A stopgap on the author's Mac: since 2026-12-24 the shared pueue daemon is started by
  `~/Library/LaunchAgents/dev.qrun.pueued.plist` (`ProcessType` `Interactive`) in place
  of Homebrew's service, with the human's OK. It goes when all projects use qrun:
  `launchctl bootout gui/$(id -u)/dev.qrun.pueued`, then delete the file.
- If the proof shows a fault that cannot be worked around, the question goes back to
  the human.
