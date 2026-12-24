# The advice "start one wait in the background and stop" is right in some harnesses and wrong in others

Date 2026-12-24. Track: agent harness conventions. The question: what happens to a `qrun run` or
`qrun wait` that takes longer than the harness allows, and is the instructions block in the README
true there? Sandboxes are in [an earlier finding](2026-12-24-agent-sandboxes.md) and left out here.

## Answer

| | What we found | Goes to |
|---|---|---|
| 1 | The block says "you are notified when it finishes" and "stop and let the one wait wake you". Codex and, by default, Gemini CLI do not wake the agent. An agent that follows the block there ends its turn, and nobody reads the result | `2026-12-24-instructions-true-in-each-harness.md` |
| 2 | Claude Code can stop a background wait: at a time limit in unattended sessions, and when a foreground subagent ends. The block says a quiet wait "is still running: do not start another" | the same ticket |
| 3 | Gemini CLI ends a command that prints nothing for 5 minutes. `run` and `wait` print nothing while they wait | idea |
| 4 | Gemini CLI gives commands a terminal, so the one-line answer to a repeated `status` never comes there | idea |
| 5 | 60 lines of 500 characters are a little more than Claude Code shows. Past 30,000 characters it shows the first 2,000, without the result line | added to `2026-12-24-long-lines-unbounded-output.md` |

A job is not harmed by any of this: it belongs to the daemon, and a second `wait` gets its result.

## How this was found

Docs and source of the harnesses, read on 2026-12-24 (links below). **None of the harnesses was run.**
Source files were read through a tool that summarises them, so names and numbers are theirs, but this
is not a line-by-line reading. What qrun does was run on macOS (Darwin 27.2.0) with the release build
of `main` and a private `QRUN_HOME`.

## The harnesses

| | Limit for a command in the foreground | At the limit | Is the agent woken when a background command ends? |
|---|---|---|---|
| Claude Code | 2 minutes, up to 10 if it asks ([docs][cc]) | moved to the background; stopped if background tasks are off or in bare mode | yes |
| Codex | returns after 10 s by default, 30 s at most ([source][cx-spec], [constants][cx-mod]) | goes on running; the agent gets a session id | not seen: the exit code comes with the next poll ([source][cx-pm]) |
| Gemini CLI | 5 minutes without output, `tools.shell.inactivityTimeout` ([docs][gm-conf]) | cancelled: TERM to the process group, KILL after 200 ms ([source][gm-kill]) | no: `backgroundCompletionBehavior` is `silent` by default ([docs][gm-conf]) |
| OpenCode v2 | 2 minutes, or what the agent asks for ([docs][oc]) | not documented | yes ([docs][oc]) |
| Copilot CLI | not found | not found | yes: the changelog speaks of "background task notifications" (1.0.125, [changelog][cp]) |
| Cursor | not documented; users report about 10 minutes, and that the agent can set `block_until_ms` ([forum][cu]) | users disagree: aborted, or moved to the background | not confirmed: posts seen only as search excerpts say yes |

[cc]: https://code.claude.com/docs/en/tools-reference#timeout-and-output-limits
[cx-spec]: https://github.com/openai/codex/blob/main/codex-rs/core/src/tools/handlers/shell_spec.rs
[cx-mod]: https://github.com/openai/codex/blob/main/codex-rs/core/src/unified_exec/mod.rs
[cx-pm]: https://github.com/openai/codex/blob/main/codex-rs/core/src/unified_exec/process_manager.rs
[gm-conf]: https://github.com/google-gemini/gemini-cli/blob/main/docs/reference/configuration.md
[gm-kill]: https://github.com/google-gemini/gemini-cli/blob/main/packages/core/src/utils/process-utils.ts
[oc]: https://opencode.ai/v2/docs/tools/
[cp]: https://github.com/github/copilot-cli/blob/main/changelog.md
[cu]: https://forum.cursor.com/t/timeout-setting-on-terminal-shell-agent-tool/148885

## 1. Codex: the agent has to stay

A long command in Codex becomes a session. The agent looks at it with an empty `write_stdin`, which
waits 5 seconds to 5 minutes (`yield_time_ms`; the upper end is the setting
`background_terminal_max_timeout`). Each look is a full turn with the whole conversation. An
[open issue](https://github.com/openai/codex/issues/13733) is about this cost: one user counted, over 17 hours, 28% of
all requests as empty looks. In the same issue somebody reports that a look of 5 minutes came back
after about 30 seconds.

So the cheapest right way in Codex is `qrun run`, then looks at that one session with the longest
`yield_time_ms`. For a wait of 10 minutes that is 2 or 3 turns, against 120 at 5 seconds each. "Do not
poll" is wrong there: an agent that does not look never learns the result.

## 2. Claude Code: a wait can be stopped

The background wait is right in a session that somebody works in: it has no time limit there. Not so in
these cases ([docs](https://code.claude.com/docs/en/tools-reference#background-commands)):

- **Unattended** (`-p`, Agent SDK, CI, cloud): a background command is stopped after 30 minutes, or 10
  when the prompt of `-p` is given as text. The agent can ask for up to 2 hours with `timeout`. It is
  told of the stop.
- **A foreground subagent**: its background commands stop when it ends. If it does what the block says,
  "stop and let the one wait wake you", it ends its own wait. Subagents run in the background by
  default, where this does not happen.
- **Bare mode, or background tasks turned off**: a command is stopped at its foreground limit.

After a stop the right thing is a new `qrun wait ID`. The block forbids a second wait and does not name
this exception. Tried: a `wait` ended with TERM, the job (exit 4) finished meanwhile, a second `wait ID`
printed its output and exited 4.

`wait ID` is also the safer thing to repeat. The same `run` again attaches only while the job is
unfinished; after that it runs the job a second time
([known](2026-12-24-one-id-two-jobs.md), part 5).

## 3. Gemini CLI: silence is taken for a hang

Its timer starts again with each output. qrun prints one line when it queues a job and then nothing
until the end:

```
  0.0s qrun: queued task 3 in group heavy
  9.6s qrun: 1 line
```

A `run` with more than 5 minutes of queue and job is therefore cancelled. Tried with the signals that
Gemini CLI sends, on the `run` that had itself started the daemon: `run` ended (143), the job went on, and
the same command attached to it and exited 0. So nothing is lost, but the agent reads "Command was
automatically cancelled" and may think that the job is gone.

A line on stderr every 4 minutes would prevent it. It costs every other agent about 15 short lines an
hour, unless it is printed only where `GEMINI_CLI=1` is set, which Gemini CLI does for each command.

## 4. Gemini CLI: `status` at a terminal

With the default `tools.shell.enableInteractiveShell`, commands run in a pseudo-terminal
([source](https://github.com/google-gemini/gemini-cli/blob/main/packages/core/src/services/shellExecutionService.ts)).
[status](../features/status.md) gives the one line "do not poll" only when stdout is not a terminal.
Tried with nothing changed between the calls: two calls into a pipe gave the table and then the one line;
two calls in a pseudo-terminal gave the table twice. The result line is also coloured there. Codex uses
pipes unless the agent asks for a terminal, and sets `NO_COLOR=1`.

## 5. How much output each one shows

- Claude Code: about 30,000 characters of a command that succeeded. Of more, only a preview of the first
  2,000 and the path of a file. Of a command that failed, start and end, 10,000 in all, but taken from the
  first 30,000 characters of the output ([docs][cc]).
- Gemini CLI: 40,000 characters. Codex: 10,000 tokens.

The limit planned for milestone 2 is 500 characters a line. With ` [N more characters]` and 60 lines that
is up to about 31,500, just over the first number, and then the result line, which comes last, is what
the agent does not see. Today, without the limit, 60 lines of 600 characters gave 36,219 bytes. The exit
code still arrives. A limit on the whole, for example 25,000 characters with the oldest lines left out first,
closes this.

## 6. `AGENTS.md`

Claude Code reads `AGENTS.md` by itself since v2.1.277, but only where there is no `CLAUDE.md` in the
directory or above it; otherwise `CLAUDE.md` has to import it with `@AGENTS.md`
([docs](https://code.claude.com/docs/en/memory#agents-md)). "Paste this into CLAUDE.md / AGENTS.md"
should say so. The docs advise fewer than 200 lines for the whole file; the block has about 25.

## What this means for qrun

The block needs one rule that depends on the harness: *if you are told when a background command
ends, start one wait and stop; if not, stay with the one wait until it returns.* The rest is common to all:
one wait per task, and a new `wait ID` only after the harness says that the old one was stopped. A
wording is in the ticket.

## Not checked

- Any harness in practice, and Cursor's rules beyond posts in its forum.
- Whether a background subagent in Claude Code goes on working after the notice that its command ended.
  The docs say that it gets the notice.
- Copilot CLI's time limits, and only the newest part of its changelog was read.
