# Agents and sandboxes

What the [README](../README.md) leaves out about giving qrun to an agent. The README has the command that adds the block, a table of the harnesses and the
settings for their sandboxes.

## The block in AGENTS.md

`(echo; qrun instructions) >> AGENTS.md` adds it. The `echo` keeps the heading of the block on a line of its own, also if the last line of the file has no
newline at its end.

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
  fails, and that the app has the same fault. So the block has its agent wait in the foreground. Its program for the terminal, `grok`, does wake the agent
  ([guide](https://github.com/xai-org/grok-build/blob/HEAD/crates/codegen/xai-grok-pager/docs/user-guide/20-background-tasks.md)).
- **Gemini CLI** is for organisations since June 2026; private accounts have Antigravity CLI. It sets `GEMINI_CLI=1`. There, `run` and `wait` print a short line on stderr every 4
  minutes, because it cancels a command that is silent for 5, and a repeated `status` gets the one line at a terminal too.
- **Another one** that reads `AGENTS.md`: the block has an agent wait in the foreground if it is not sure that it is woken.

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
- **Gemini CLI** and **`grok`** with their sandbox on: not known.

The settings match only a plain call. Agents should write `qrun run -C DIR -- CMD`, not `cd DIR && qrun run`, and use no redirections.

A command that a sandbox blocks ends at once with exit 2 and `qrun: a sandbox blocks qrun: ...`. Nothing is queued then.

On Linux, a sandbox that can write to qrun's folder kills a daemon that is started in it, and its jobs. qrun then starts none, or warns. In Codex it cannot see
this if anything stands around the call (`cd DIR; qrun submit`, `2>&1`, a pipe, `timeout`): `submit` prints an id, and the job is lost. The settings prevent it.
