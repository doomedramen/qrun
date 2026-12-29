# The README is short, and three pages behind it hold the rest for users

| Field | Value |
|---|---|
| Date | 2026-12-28 |
| Made by | agent |
| Ticket | 2026-12-26-readme-for-a-newcomer.md |
| Status | to review |

## Decision

1. The README says what qrun is for, how to install it, how to give it to agents, and what to know before the first benchmark.
2. The rest for people who use qrun is in [using](../using.md) (commands, output, groups, settings), [agents](../agents.md) (each harness, what the sandbox settings
   open) and [installing](../installing.md) (the daemon, permissions on macOS, logouts, containers, upgrades).
3. A command, number or setting is in one of these four only, except the block for agents; the README may sum up in a sentence what a page explains. A feature doc may state the same fact for whoever builds qrun, as before.
4. The README links to `blob/main` on GitHub, never relatively.

## Why

- The ticket asks for a README that a newcomer takes in at once, with nothing lost and no fact twice.
- The feature docs hold every edge case with its test. They are what an implementer needs, and too long for a user. The README repeated a part of them before,
  so there is no new copy, only a new place.

## Alternatives considered

- **Link to the feature docs only.** Less to keep in step. But a user would look for `QRUN_HOME` or the permission of macOS in 600 lines on how the daemon is built.
- **One page.** It would be the old README again, with commands, macOS and Codex in one list.
- **Links to the tag of the version** (`blob/v0.2.0`). They would fit an old version on crates.io, but do not work before the tag exists, and the README on
  `main` would lead to old pages.

## Consequences

- A change to what qrun does can touch a feature doc and one of these pages.
- [`docs/README.md`](../README.md) lists the pages. `tests/integration.rs` reads how to detach a process from `docs/using.md`.
- The pages on `main` describe the newest qrun, also for a reader who comes from an older version on crates.io.
