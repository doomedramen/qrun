# A watch changes nothing about the terminal, refuses `TERM=dumb`, and says "(no daemon)"

| Field | Value |
|---|---|
| Date | 2026-12-27 |
| Made by | agent |
| Ticket | 2026-12-26-status-watch-for-people.md |
| Status | to review; point 3 has one more case since [a watch names a daemon it cannot reach](2026-12-29-a-watch-names-a-daemon-it-cannot-reach.md): a daemon that runs and cannot be reached |

## Decision

1. `status --watch` draws in the normal window with three codes: to the top left (`ESC [ H`), erase the rest of the line (`ESC [ K`)
   and what is below (`ESC [ J`). When it begins, goes on after Ctrl-Z or finds the window larger, it first moves what is there out
   at the top, to the lines that the terminal keeps. It hides no cursor, uses no second screen and changes no setting.
2. It is also refused where `TERM` is `dumb`, with the same line.
3. Without a daemon it says `qrun: queue empty (no daemon)`. With one that does not answer it says so in the place of the table
   and goes on asking. Any other error ends it.
4. It asks with a new connection each second, as `wait` does four times a second.

## Why

1. What was not changed need not be put back. So each end is right without a line of code for it: any signal, also KILL, an error, a
   closed window. The rows of the last table need not be counted either, which goes wrong when the terminal wraps lines anew in a
   narrower window, or when somebody presses Return.
2. An agent's harness can give its commands a terminal. Gemini CLI does so always and sets `GEMINI_CLI`. Codex does when the agent asks
   for one, and sets `TERM=dumb` ([source](https://github.com/openai/codex/blob/main/codex-rs/core/src/unified_exec/process_manager.rs),
   read on 2026-12-27). `dumb` says that the terminal takes no codes, so a person there would see no table drawn in place either.
3. The ticket asks for an empty queue without a daemon. A daemon that was stopped can have left queued jobs, which go on with the next
   command, and only a daemon knows of them ([status](../features/status.md), "Errors"). The two words keep the line true.
4. The least code ([goals](../goals.md), priority 3), and hardly any CPU. The numbers are in the ticket.

## Alternatives considered

- **The second screen of the terminal**, as `top` uses it: nothing of the shell moves. But each end would have to leave it and print the last table,
  in a signal handler, and after KILL the terminal would stay in it.
- **Drawing where the cursor is**, going up by the number of rows: see 1.
- **`CLAUDECODE`, `CODEX_CI` and the like as a sign of an agent**: a person who starts a shell from there would be kept out. The programs of these
  agents have no terminal, or a dumb one.
- **Starting the daemon to see its queue**: the ticket rules it out.
- **One connection for all questions**: a second way to ask, with its own case for a daemon that ends.

## Consequences

- When a person makes the window larger, an old table can stay among the lines that the terminal keeps.
- Updated: [status](../features/status.md), [daemon](../features/daemon.md), [architecture](../architecture.md).
