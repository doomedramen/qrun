# What we say about the eight harnesses holds, except for `grok`; three we leave out kill a wait after minutes, and a hook can hand over the block

Date 2026-12-29. Track: agent harness conventions. The question: what does each well-known harness do with a tool that takes long, as of
today, and does [Agents and sandboxes](../agents.md) still say it rightly? Builds on [one wait in one turn](2026-12-27-one-wait-in-one-turn.md),
[a stopped wait](2026-12-25-when-a-harness-stops-a-wait.md) and [other queues for agents](2026-12-26-other-queues-for-agents.md).

## Answer

| | What we found | Goes to |
|---|---|---|
| 1 | Claude Code, Codex, Antigravity CLI, OpenCode, Copilot CLI and the Grok Build app: what the README and the block say holds | nothing to do |
| 2 | `grok` 2.x runs another harness than the one our proof is about. That it wakes its agent is not known any more | ticket `2026-12-29-what-the-docs-say-about-harnesses.md` |
| 3 | Unattended runs have limits that our docs leave out: `copilot -p` leaves after 10 minutes, `claude -p` stops a wait after 10 | same ticket |
| 4 | Harnesses we do not name fall into two kinds. VS Code, Crush, Kiro, Qwen Code and Devin wake their agent. Goose, Kilo Code and Cline's CLI kill a wait after 5 minutes, 2 minutes and 30 seconds | same ticket |
| 5 | In Zed no setting lets out qrun alone: its sandbox is on or off for all commands. Devin CLI has a setting for one command | same ticket |
| 6 | A `SessionStart` hook that runs `qrun instructions` should give Claude Code and Codex the block in every project, never out of date | PROPOSED in [knowledge](../knowledge.md) |
| 7 | One plugin with a hook can reach Codex, Copilot, Antigravity, Grok Build and Kiro, but needs a small new output from qrun | PROPOSED, same place |
| 8 | The idea of a hook that refuses a heavy command fits nearly all of them, not only two | added to the idea that is there |

The block needs no change for any of this. Its rule "if unsure, wait in the foreground" and "only if told it was stopped, start `qrun wait ID` again" is
right for every harness below.

## How this was found

Read on 2026-12-29: current docs, changelogs and public sources, each linked at its claim. Files were fetched and searched, not read whole. Of the
sources, `main` was read, except for OpenCode (v2.7.0) and Codex (0.180.0, whose limits are the same on `main`). **No harness was run**, so what an
agent then does with it is not shown. Run here: `qrun instructions` and a small hook script by hand (parts 4 and 5).

## 1. The ones we name

- **Claude Code** (2.1.358): nothing new for a session with a person. In an unattended one a background command is stopped after 30 minutes, and
  after 10 in a `claude -p` whose prompt is given as text; the agent can ask for up to 2 hours. `BASH_DEFAULT_TIMEOUT_MS` and `BASH_MAX_TIMEOUT_MS`
  raise both ([docs][cc-tools]). The setting `excludedCommands` still works as we say, and its list of what keeps a call in the sandbox (`cd`, a
  redirection, a full path, `$( )`) is the reason for our "plain call" ([docs][cc-excl]).
- **Codex** (0.180.0): unchanged. Its [docs on rules][cx-rules] confirm the plain call: with a redirection, a variable or a `$( )` the whole script
  counts as one command, and no rule for a prefix fits it.
- **Antigravity CLI** (1.6.5): the agent itself says how long a command stays in the foreground, `WaitMsBeforeAsync` ([docs][ag-hooks]). This was "not found"
  before. `agy -p` has no time limit by default ([docs][ag-headless]).
- **OpenCode** (2.7.0): 2 minutes, at most 10, then the command moves to the background and the agent is told. This was "not documented" before. A
  `timeout` given together with `background: true` **stops** the command ([source][oc-shell]). In its Code Mode a shell call is stopped after 10 minutes,
  with `timeout: 0` never ([pull request][oc-pr]).
- **Copilot CLI** (1.0.129): `copilot -p` waits for background commands 600 seconds at most and then leaves; `COPILOT_TASK_WAIT_TIMEOUT_SECONDS` changes it
  ([docs][cp-ref]). With the sandbox on, a detached command cannot be sandboxed. Copilot asks, and then runs it outside
  ([docs][cp-sbx]). A setting that lets out one command for good was again not found, nor the limit in the foreground.
- **Grok Build, the app**: nothing new.
- **Gemini CLI**: still 0.74.1, so not looked at again.

In all of these the job goes on when the wait is cut. Only its result is unread, and `qrun wait ID` gives it.

## 2. `grok` is another program now

Since 2026-11-30 there is a CLI 2.x that keeps the look of `grok` and runs on the harness of the app, the former Cursor ([what's new][gk-new]). Our "wakes the agent: yes"
rests on a guide in the repository `xai-org/grok-build`, last pushed on 2026-09-29, so before that. The [page on background tasks][gk-bg] of today says that the agent
collects the output when it needs it, and promises no waking. For the app we say "not known" for the same reason, so the same should stand for `grok`.

The block names only "the Grok Build app" as unsure. An agent in `grok` finds itself in neither list and falls under "unsure", which is right.

Its sandbox is still off by default. The profile `workspace` allows writing only in the project, `~/.grok/` and the temporary folder
([docs][gk-sbx]), so `~/.qrun` would be out of reach: read from the docs, not tried.

## 3. The ones we leave out

Chosen by stars on GitHub, or because a large company is behind them. Roo Code is archived, and Aider had its last push in May 2026.

| Harness | Reads `AGENTS.md` | A long command in the foreground | Woken |
|---|---|---|---|
| VS Code, Copilot's agent | [yes][v-ins] | after 5 minutes without output it moves to a background terminal and runs on ([source][v-conf]) | yes |
| Pi | [yes][pi-conf] | no limit unless the agent sets one, no background ([source][pi-bash]) | not needed |
| Zed's own agent | [yes][zed-ins] | no limit unless the agent sets one; then killed. No background ([source][zed-term]) | not needed |
| Crush | [yes][crush-conf] | after 60 seconds it moves to the background ([source][crush-bash]) | yes |
| Kiro CLI | [yes][kiro-st] | after 60 seconds it moves to the background, not in subagents ([docs][kiro-bg]) | yes |
| Devin CLI, once Windsurf | [yes][devin-conf] | goes on in the background | yes, since a fix of 2026-12-22 ([changelog][devin-log]) |
| Qwen Code | not checked | cancelled after 2 minutes; a background command runs on ([source][qwen-shell]) | yes |
| Goose | [yes][goose-hints] | **killed after 5 minutes**, more with `timeout_secs`; no background ([source][goose-shell]) | no |
| Kilo Code | [yes][kilo-md] | **stopped after 2 minutes**, more with `timeout`; no background ([source][kilo-shell]) | no |
| Cline, its CLI | [yes][cline-rules] | **killed after 30 seconds**, no background ([source][cline-def]) | no |
| Cline in VS Code | the same | after 5 minutes the agent goes on without it, the command stays in the terminal; the next one may close it ([source][cline-vsc]) | not seen |

What it means:

- Where the agent is woken or there is no limit, the block fits as it is. `qrun wait` prints nothing for long, so in VS Code it reaches the 5 minutes; that does no harm.
- In Goose and Kilo Code the agent should give `qrun wait ID` a long limit of its own. Otherwise each cut costs a turn.
- In Cline's CLI a wait of an hour is about 120 turns, unless the limit can be raised. We found where the 30 seconds are set in the source, but no setting for users.

**Sandboxes.** Zed's keeps commands from opening Unix sockets, so qrun is blocked. The agent can ask for one call outside, and the only setting for good,
`allow_unsandboxed`, turns the sandbox off for all commands ([docs][zed-sbx]). Devin CLI's is optional and can leave out single commands
([docs][devin-sbx]). Those of VS Code, Kilo Code and Kiro are off by default ([source][v-conf], [docs][kilo-sbx], [docs][kiro-sbx]). Pi has none ([docs][pi-index]).

## 4. The block without `AGENTS.md`

Claude Code and Codex both add what a `SessionStart` hook prints as plain text to what the model sees, and run it again after the conversation was compacted
([docs][cc-hooks], [docs][cx-hooks]). So this alone, in `~/.claude/settings.json` or `~/.codex/hooks.json`, should do what the block in `AGENTS.md` does:

```json
{"hooks": {"SessionStart": [{"hooks": [{"type": "command", "command": "qrun instructions"}]}]}}
```

- **For it**: every project at once, no file of a project changed, and always the text of the installed version. The step "replace the old block after an upgrade" goes away.
- **Tried by hand**: `qrun instructions` ends with 0 and nothing on stderr, also when a sandbox forbids it all writing and the network. It makes no file and
  starts no daemon. The text has 3,405 bytes. Claude Code cuts at 10,000 characters.
- **Against it**: it is per person, so a team still needs `AGENTS.md`. Codex runs it only after its user has reviewed and trusted it. Subagents of Claude Code
  do not get it: for them the text has to be JSON, in `SubagentStart`. With the block in `AGENTS.md` too, the agent reads it twice.

Others take text at the start of a session only as JSON: [Antigravity][ag-hooks], [Copilot CLI][cp-hooks], [the Grok Build app][gb-hooks] and
[Devin CLI][devin-hooks]. `grok` ignores it ([docs][gk-hooks]).

**One plugin for five.** Agent Plugins 1.1, of 2026-12-16, packs skills and hooks so that one package works in ChatGPT and Codex, GitHub Copilot, Antigravity, Grok
Build and Kiro; Claude Code is not on the list ([announcement][ap-news]). Its hook names one program and must answer in JSON, `{"additional_context": "..."}` at the start of a
session ([docs][ap-hooks]). So `qrun` could be that program itself if it could print the block in this form. The hook does not run for subagents.

**A skill is weaker.** Codex shows its model only the names of skills since 0.176.0, not the descriptions ([docs][cx-skills]). One called `qrun` would say nothing to an agent
that has never heard of it. The name would have to be the task, such as `queue-heavy-tests-and-benchmarks`.

## 5. A hook that refuses a heavy command

The idea is in [knowledge](../knowledge.md) for Claude Code and Codex. By their docs these can do it too: [Antigravity][ag-hooks], [Copilot CLI][cp-hooks],
[both Grok Builds][gk-hooks], [Kiro][kiro-hooks], [Devin CLI][devin-hooks], [Droid][droid-hooks] and [Goose][goose-hooks]. Many can also rewrite the command.
Refusing is better for us: a rewritten `cargo test | tail` would have to be put into `sh -c` with the right quotes, and the agent would not learn it.

A script of 10 lines that reads the command with `jq`, lets through what has `qrun ` in it and refuses `cargo test`, `cargo bench` and `pytest` with exit 2 was tried by hand,
with input written after the docs of Claude Code. It refused `cargo test 2>&1 | tail -20` and let `qrun run -- cargo test` and `ls` pass. It also refused two that are harmless:

- `cargo test --no-run`, which our own block tells agents to run outside the queue;
- `git commit -m "fix cargo test"`, since it looks at text and not at commands.

So a recipe in our docs has to let `--no-run` pass and look only at the start of a command. In Copilot CLI any error of such a script refuses the
command, so a faulty one would stop all work there. In the others that say it, an error lets the command run.

## What this means for qrun

- One ticket for the docs, no change to the program or the block.
- Of the ideas, the `SessionStart` hook is the cheapest: some lines in `docs/agents.md` after one trial in each of the two harnesses.

## Not checked

- Anything in a running harness: whether the hook's text reaches the model, and whether `grok` 2.x wakes its agent.
- The limits of Amp and Droid. Both have a way to wait for background work; the numbers were not found.
- OpenHands, Warp, Junie and Kimi Code.
- What a harness gives a command as standard input: ticket `2026-12-29-a-script-on-standard-input-never-runs.md` has it.

[cc-tools]: https://code.claude.com/docs/en/tools-reference#background-commands
[cc-excl]: https://code.claude.com/docs/en/settings-reference#sandbox-excludedcommands
[cc-hooks]: https://code.claude.com/docs/en/hooks
[cx-rules]: https://learn.chatgpt.com/docs/agent-configuration/rules.md
[cx-hooks]: https://learn.chatgpt.com/docs/hooks.md
[cx-skills]: https://learn.chatgpt.com/docs/build-skills.md
[ag-hooks]: https://antigravity.google/docs/hooks
[ag-headless]: https://antigravity.google/docs/cli/headless
[oc-shell]: https://github.com/anomalyco/opencode/blob/v2.7.0/packages/core/src/tool/plugin/shell.ts
[oc-pr]: https://github.com/anomalyco/opencode/pull/75726
[cp-ref]: https://docs.github.com/en/copilot/reference/copilot-cli-reference/cli-command-reference
[cp-sbx]: https://docs.github.com/en/copilot/how-tos/cloud-and-local-sandboxes/configuring-local-sandbox-settings
[cp-hooks]: https://docs.github.com/en/copilot/reference/hooks-reference
[gk-new]: https://docs.grok.com/build/whats-new.md
[gk-bg]: https://docs.grok.com/build/features/background-tasks.md
[gk-sbx]: https://docs.grok.com/build/features/sandbox.md
[gk-hooks]: https://docs.grok.com/build/features/hooks.md
[gb-hooks]: https://docs.grok.com/build/agents-window/hooks.md
[v-ins]: https://code.visualstudio.com/docs/agent-customization/custom-instructions.md
[v-conf]: https://github.com/microsoft/vscode/blob/main/src/vs/workbench/contrib/terminalContrib/chatAgentTools/common/terminalChatAgentToolsConfiguration.ts
[pi-conf]: https://github.com/earendil-works/pi/blob/main/packages/coding-agent/docs/configuration.md
[pi-bash]: https://github.com/earendil-works/pi/blob/main/packages/coding-agent/src/core/tools/bash.ts
[pi-index]: https://github.com/earendil-works/pi/blob/main/packages/coding-agent/docs/index.md
[zed-ins]: https://github.com/zed-industries/zed/blob/main/docs/src/ai/instructions.md
[zed-term]: https://github.com/zed-industries/zed/blob/main/crates/agent/src/tools/terminal_tool.rs
[zed-sbx]: https://github.com/zed-industries/zed/blob/main/docs/src/ai/sandboxing.md
[crush-conf]: https://github.com/charmbracelet/crush/blob/main/internal/config/config.go
[crush-bash]: https://github.com/charmbracelet/crush/blob/main/internal/agent/tools/bash.go
[kiro-st]: https://kiro.dev/docs/steering.md
[kiro-bg]: https://kiro.dev/docs/cli/chat/background-jobs.md
[kiro-sbx]: https://kiro.dev/docs/sandbox.md
[kiro-hooks]: https://kiro.dev/docs/hooks/types.md
[devin-conf]: https://docs.devin.ai/cli/reference/configuration/config-file.md
[devin-log]: https://docs.devin.ai/cli/changelog/stable.md
[devin-sbx]: https://docs.devin.ai/cli/sandbox.md
[devin-hooks]: https://docs.devin.ai/cli/extensibility/hooks/lifecycle-hooks.md
[droid-hooks]: https://docs.factory.com/harness/hooks.md
[qwen-shell]: https://github.com/QwenLM/qwen-code/blob/main/packages/core/src/tools/shell.ts
[goose-hints]: https://github.com/aaif-goose/goose/blob/main/documentation/docs/guides/context-engineering/using-goosehints.md
[goose-shell]: https://github.com/aaif-goose/goose/blob/main/crates/goose/src/agents/platform_extensions/developer/shell.rs
[goose-hooks]: https://github.com/aaif-goose/goose/blob/main/documentation/docs/guides/context-engineering/hooks.md
[kilo-md]: https://github.com/Kilo-Org/kilocode/blob/main/packages/kilo-docs/pages/customize/agents-md.md
[kilo-shell]: https://github.com/Kilo-Org/kilocode/blob/main/packages/opencode/src/tool/shell.ts
[kilo-sbx]: https://github.com/Kilo-Org/kilocode/blob/main/packages/kilo-docs/pages/getting-started/settings/sandboxing.md
[cline-rules]: https://docs.cline.bot/customization/cline-rules.md
[cline-def]: https://github.com/cline/cline/blob/main/sdk/packages/core/src/extensions/tools/definitions.ts
[cline-vsc]: https://github.com/cline/cline/blob/main/apps/vscode/src/sdk/vscode-run-commands-tool.ts
[ap-news]: https://vercel.com/changelog/agent-plugins-1-1-brings-portable-hooks-to-agents
[ap-hooks]: https://agent-plugins.org/plugin-authors/hooks
