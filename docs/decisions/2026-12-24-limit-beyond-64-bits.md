# A limit beyond 64 bits is a TOML syntax error, not a bad limit

| Field | Value |
|---|---|
| Date | 2026-12-24 |
| Made by | agent |
| Ticket | 2026-12-24-config-sets-group-limit.md |
| Status | to review |

## Decision

A limit that does not fit in TOML's own integers of 64 bits, such as
`gpu = 99999999999999999999`, prints the message for a file that is not valid TOML:
`qrun: bad config: line 2: number too large to fit in target type`. A limit that TOML can
hold but that does not fit in 32 bits prints the message for a bad limit, with the name of
the group.

## Why

[groups](../features/groups.md) has a rule for each case, and TOML requires a parser to
reject such a number. The line names the place and the reason, the exit code is 125, and
nothing is queued, so both messages lead to the same repair.

## Alternatives considered

- The bad limit message here too: the parser stops at the number and does not say which
  group it belongs to. qrun would have to recognise the parser's wording and read the
  group's name out of the text itself.

## Consequences

`docs/features/groups.md` says so, and a unit test holds both messages.
