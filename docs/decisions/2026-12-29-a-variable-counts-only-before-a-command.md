# `NAME=value` is quoted as a variable only when a command follows it

| Field | Value |
|---|---|
| Date | 2026-12-29 |
| Made by | agent |
| Ticket | 2026-12-29-variable-with-a-space-is-not-set.md |
| Status | to review |

## Decision

1. In each argument before the command that has the form `NAME=value`, with a name that a shell accepts, only the value is quoted.
2. If all arguments have this form, there is no command, and each is quoted as a whole, as before.

## Why

- Point 1 is the ticket.
- Point 2: somebody may give a command line in one argument, `qrun run -- 'A=1 make'`. Until now it ended with `command not found`, exit 127. With point 1 alone
  it would set `A` to `1 make`, run nothing and end with `ok (exit 0)`. An agent would take that for a passed build.
  Priority 1 in [goals](../goals.md), correctness: the right exit code.

## Alternatives considered

- **Point 1 alone.** It is the simpler rule, but it turns an error into a false success.
- **Refuse arguments without a command.** `qrun run -- A=1` ends with exit 0 today. A new error is more than the ticket asks for.

## Consequences

- `qrun run -- A=1`, whose value needs no quoting, still ends with exit 0, as it did before.
- A program whose own name has the form `NAME=value` and needs quoting, and that has arguments, was started by its name until now. It needs its path, `./A=x\ y`.
  One whose name needs no quoting was taken for a variable before too.
- [run](../features/run.md), "Behaviour", 2, says it.
