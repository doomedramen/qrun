# The name stays qrun

| Field | Value |
|---|---|
| Date | 2026-12-30 |
| Made by | human |
| Ticket | 2026-12-26-keep-the-name-qrun.md |
| Status | accepted |

## Decision

The tool, its command, its crate and its repository keep the name `qrun` for the first release and after it.

## Why

- The name was free on crates.io and Homebrew when it was looked up on 2026-12-26.
- Microsoft's Qlib installs a command of the same name, but the two meet only where a Python environment with Qlib is active.
- All text, settings and projects use the name already.

## Alternatives considered

- **Another name.** It would avoid the clash with Qlib and with a small `qrun` on PyPI, at the price of a second change of name everywhere.

## Consequences

- After the first publish a change of name is hard.
- Trademarks were not looked up.
- The README tells people with Qlib which `qrun` they get.
- It confirms [the choice of the name](2026-12-24-rename-to-qrun.md).
