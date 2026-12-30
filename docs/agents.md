# Agents and sandboxes

What the [README](../README.md) leaves out about giving qrun to an agent. The README has the command that adds the block, a table of the harnesses and the
settings for their sandboxes.

## The block in AGENTS.md

The command is in the README. Its `echo` keeps the heading of the block on a line of its own, also if the last line of the file has no newline at its end.

**After an upgrade of qrun**, replace the old block: first delete it from `AGENTS.md`, from the line `## Heavy jobs: use qrun` (`use agentq` in a very old
one) to the next heading or the end of the file, then run the command again. If you only run the command again, the file holds two sets of rules that
contradict each other.

What the block leaves out, for you:

- `timeout`: macOS 27 and Linux have it. If your macOS says `timeout: command not found`, `brew install coreutils` installs it.
- `/usr/bin/time`: macOS has it. On Ubuntu and Debian install the package `time`, or use `bash -c 'time -p CMD'`.

## Each harness

- **Claude Code** reads `AGENTS.md` from v2.1.277 on (some sessions, such as those on Amazon Bedrock, from v2.1.281), and only where there is no
  `CLAUDE.md`, `.claude/CLAUDE.md` or `CLAUDE.local.md` in the directory or above it. Your own `~/.claude/CLAUDE.md` does not count
  ([docs](https://code.claude.com/docs/en/memory#agents-md)). Where there is one, or with an older version, the line `@AGENTS.md` in `CLAUDE.md` imports the file.
- **Codex** reads `AGENTS.override.md` in place of `AGENTS.md` where there is one, and no such file in a project that is marked as untrusted. A message from you ends the long wait
  of the block early, one from a subagent does not.
- **Grok Build**, the desktop app that was called Cursor: its docs do not say that it wakes the agent when a background command ends. A user of its sister product
  Grok Bot [reports](https://forum.cursor.com/t/grok-bot-local-execution-background-shell-exits-but-agent-chat-often-not-woken-silent-miss/176625) that this often
  fails, and that the app has the same fault. So the block has its agent wait in the foreground. Whether its program for the terminal, `grok`, wakes the agent
  is not known either: its [docs](https://docs.grok.com/build/features/background-tasks.md) say only that the agent collects the output when it needs it.
- **Gemini CLI** is for organisations since June 2026; private accounts have Antigravity CLI. It sets `GEMINI_CLI=1`. There, `run` and `wait` print a short line on stderr every 4
  minutes, because it cancels a command that is silent for 5, and a repeated `status` gets the one line at a terminal too.
- **Another one** that reads `AGENTS.md`: the block has an agent wait in the foreground if it is not sure that it is woken. What their docs and sources say
  (read on 2026-12-30, not tried; links in the [finding](research/2026-12-29-harnesses-that-kill-a-wait.md)):
  - VS Code's agent, Crush, Kiro CLI and Devin CLI wake the agent when a background command ends. Pi and Zed's agent have no time limit unless the agent sets one.
    In all of these one wait is enough.
  - Goose ends a command after 5 minutes ([source](https://github.com/aaif-goose/goose/blob/main/crates/goose/src/agents/platform_extensions/developer/shell.rs)),
    Kilo Code after 2 ([source](https://github.com/Kilo-Org/kilocode/blob/main/packages/opencode/src/tool/shell.ts)). Raise that before
    you start them, for 4 hours: `GOOSE_DEFAULT_EXTENSION_TIMEOUT=14400`, `KILO_EXPERIMENTAL_BASH_DEFAULT_TIMEOUT_MS=14400000`. Or the agent gives the one wait
    a limit: `timeout_secs` (seconds), `timeout` (milliseconds). Goose's variable also covers its extensions.
  - Cline's CLI ends each command after 30 seconds ([source](https://github.com/cline/cline/blob/main/sdk/packages/core/src/extensions/tools/definitions.ts)), and
    we found no setting for it. No wait can last there, so that CLI does not fit long jobs.

## Unattended runs

With nobody there, Claude Code and Copilot CLI limit the wait in the background that the block asks for (their docs, read on 2026-12-30). The job goes on after it, but
its result may stay unread. So set the limit above the longest wait you expect, queue included:

- **Claude Code** stops a background command after 30 minutes, and after 10 in a `claude -p` with its prompt as text
  ([docs](https://code.claude.com/docs/en/tools-reference#time-limit-for-background-commands)). The agent can ask for up to 2 hours. For 4 hours:
  `BASH_DEFAULT_TIMEOUT_MS=14400000`. This also becomes the limit of commands in the foreground. `BASH_MAX_TIMEOUT_MS` raises only what the agent can ask for.
  If a background subagent waits, `claude -p` also needs `CLAUDE_CODE_PRINT_BG_WAIT_CEILING_MS=14400000`
  ([docs](https://code.claude.com/docs/en/headless#background-tasks-at-exit)).
- **Copilot CLI**: `copilot -p` waits at most 10 minutes for background commands, then it exits
  ([docs](https://docs.github.com/en/copilot/reference/copilot-cli-reference/cli-command-reference)). For 4 hours: `COPILOT_TASK_WAIT_TIMEOUT_SECONDS=14400`.

## What the sandbox settings open

The daemon and its jobs run outside every sandbox. So with these settings an agent can run anything with your full access: `qrun run -- ANYTHING`.

- **Codex**: `decision = "prompt"` in place of `"allow"` asks you each time. With network access on, Codex can reach a running daemon with no setting at all, and so can
  run commands outside its sandbox. Any daemon that runs commands, such as Docker's, has the same gap.
- **Antigravity CLI**: with `command(qrun)` the agent may run qrun outside the sandbox without a question; the [docs](https://antigravity.google/docs/permissions) do not
  promise that it always does. Its sandbox is on in the mode `auto`, the default on private accounts.
- **Grok Build, the app**: its [docs](https://docs.grok.com/build/agents-window/agent/security/run-modes.md) promise that allowlisted commands run outside the sandbox only in
  Auto-review mode, the default. In Allowlist mode with sandboxing on they can run inside it.
- **Copilot CLI**: with its sandbox on, it can ask you to let a blocked command out. We found no
  [setting](https://docs.github.com/en/copilot/how-tos/cloud-and-local-sandboxes/configuring-local-sandbox-settings) that lets out one command for good.
  A command in the background, as the block asks for, cannot be sandboxed at all: Copilot asks you before it starts, and then runs it outside
  ([docs](https://docs.github.com/en/copilot/reference/copilot-cli-reference/cli-command-reference)). With "Allow sandbox bypass" off it is refused.
- **Zed**: its sandbox blocks qrun, and no setting lets out qrun alone. The agent can ask you to let out a call; `allow_unsandboxed` turns the sandbox off for all
  its commands ([docs](https://zed.dev/docs/ai/sandboxing)).
- **Devin CLI**, with `--sandbox`: `{"sandbox": {"excluded": {"allow": ["Exec(qrun *)"]}}}` in its config lets out qrun alone, but not in an interactive session:
  commands in its persistent shell always stay inside ([docs](https://docs.devin.ai/cli/sandbox.md)).
- **Gemini CLI** and **`grok`** with their sandbox on: not known.

The settings match only a plain call. Agents should write `qrun run -C DIR -- CMD`, not `cd DIR && qrun run`, and use no redirections.

A command that a sandbox blocks ends at once with exit 125 and `qrun: a sandbox blocks qrun: ...`. Nothing is queued then.

On Linux, a sandbox that can write to qrun's folder kills a daemon that is started in it, and its jobs. qrun then starts none, or warns. In Codex it cannot see
this if anything stands around the call (`cd DIR; qrun submit`, `2>&1`, a pipe, `timeout`): `submit` prints an id, and the job is lost. The settings prevent it.
