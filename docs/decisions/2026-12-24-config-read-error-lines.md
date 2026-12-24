# An unreadable config file or a `groups` that is not a table is a bad config, with these lines

| Field | Value |
|---|---|
| Date | 2026-12-24 |
| Made by | agent |
| Ticket | 2026-12-24-config-silently-ignored.md |
| Status | to review |

## Decision

- A config file that exists but cannot be read:
  `qrun: bad config: cannot read PATH: REASON`, with the system's reason.
- `groups` is not a table: `qrun: bad config: groups must be a table`.
- A syntax error for which the TOML parser gives no message:
  `qrun: bad config: line N: not valid TOML`.
- "Missing" covers a path whose parent is not a directory (`HOME=/dev/null`), because no
  file can exist there. It stays "no config file".

## Why

`docs/features/run.md` says a bad config is one line, exit 125, and
`docs/features/groups.md` excuses only a missing file. The texts follow the pattern of
the existing `qrun: bad config: ...` lines. The path is named because `QRUN_CONFIG` can
point anywhere.

## Alternatives considered

- Warn and go on with limit 1: a configured limit would still be ignored.
- "unexpected end of file" as the fallback reason: wrong if the parser ever gives an
  empty message for another error.

## Consequences

`docs/features/groups.md` states the messages. Where the user may not read the config
file, `run` and `submit` now fail instead of using limit 1.
