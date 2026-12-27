# In Codex a whole wait can cost one turn, but not the way our block says; Cursor and Gemini CLI have changed

Date 2026-12-27. Track: agent harness conventions. The question: is what the README and the block for agents say about each harness still true
in the current versions, and is there something new that makes one wait cheaper or more certain? Builds on
[waiting in each harness](2026-12-24-waiting-in-each-harness.md) and [a stopped wait](2026-12-25-when-a-harness-stops-a-wait.md).

## Answer

| | What we found | Goes to |
|---|---|---|
| 1 | In Codex `yield_time_ms` 300000, which our block asks for, is not enough. A second clock around it hands the turn back after 30 seconds, then after 10. Set both, in a small loop, and a wait of hours costs one turn | ticket `2026-12-27-block-for-the-harnesses-of-today.md` |
| 2 | Codex's own instructions tell most of its models not to wait longer than 60 seconds. This is one reason why they ask again and again | same ticket |
| 3 | Cursor has been called Grok Build since 2026-11-30. Its files are still in `~/.cursor/` | same ticket, `2026-12-26-readme-for-a-newcomer.md` |
| 4 | Gemini CLI is now for companies only. Private users have Antigravity CLI (`agy`), which wakes its agent, reads `AGENTS.md` and has its sandbox on by default | the same two |
| 5 | Gemini CLI does not read `AGENTS.md` by default, so our command for adding the block does nothing there | the same two |
| 6 | Codex and Antigravity cut long instruction files at the end, which is where our command puts the block | `2026-12-26-readme-for-a-newcomer.md` |
| 7 | What we say about Claude Code, OpenCode and Copilot CLI holds | nothing to do |
| 8 | qrun could tell an agent in Codex the right call at the moment it needs it | PROPOSED in [knowledge](../knowledge.md) |

## How this was found

Read on 2026-12-27: docs and changelog of Claude Code (2.1.358), source and docs of Codex 0.180.0, docs of Gemini CLI (stable 0.74.1), docs and
changelog of Antigravity CLI (1.6.4), docs of Grok Build and the public source of its terminal program (last commit 2026-09-29, so from before Cursor's
harness went into it), docs of OpenCode v2, docs and changelog of Copilot CLI (1.0.129). Files were fetched and searched, not read whole.
**No harness was run.** Measurements are by users, and each is linked.

## 1. Codex: two clocks

All models in the [list that Codex 0.180.0 brings along][cx-models], except `gpt-5.5`, are marked `code_mode_only`: the model does not call the shell
itself but writes a short JavaScript program, and the program calls the shell. So there are two limits, one inside the other:

| | Returns to its caller after | Can be set to |
|---|---|---|
| the shell command, `exec_command` | 10 s | 30 s at most ([source][cx-ue]) |
| a look at it, `write_stdin` without input | 0.25 s, raised to 5 s | 300 s at most, `background_terminal_max_timeout` ([source][cx-ue]) |
| the program around them, `exec` | **30 s** ([source][cx-cfg]) | no limit seen in the CLI; `// @exec: {"yield_time_ms": N}` as its first line |
| a look at the program, `wait` | **10 s** ([source][cx-rt]) | the same, its own `yield_time_ms` |

Each return of the last two is a turn of the model with the whole conversation. An agent that follows our block sets the second row to 300 s, and the third
still hands back after 30. This may be why a look of 5 minutes came back after about 30 seconds, which the first finding could not explain; the
[user who measured it][cx-31] does not say whether a program was around the call.

With both set, the program does the waiting:

```js
// @exec: {"yield_time_ms": 43200000}
let r = await tools.exec_command({cmd: "qrun wait 12"});
while (r.session_id) r = await tools.write_stdin({session_id: r.session_id, yield_time_ms: 300000});
text(r);
```

The names of tools and fields are from the [source][cx-spec]. **The snippet was not run.** The method was, by two users:

- A command of 61.5 minutes took about 26 turns in the ordinary way and 1 with such a loop, whose `exec` was set to 3500 s
  ([report][cx-lab], Codex 0.160.0).
- `exec` and `wait` held for 6 and for 12 hours without a turn, and returned a few seconds after the process ended
  ([64090][cx-64090], Codex 0.172.0).

The same issue shows the other side: an agent with 300 s inside and 1 s outside looked 852 times, for 62 million tokens. And it names a price: a message from
a subagent does not interrupt such a wait. In 0.180.0 a signal called `preempt` ends the program's wait early; what sends it was not looked up.

A user can also raise the 30 s for all programs: `default_exec_yield_time_ms` under `[features.code_mode]` in `~/.codex/config.toml`. It is in the source and
[missing in the docs][cx-65870]. A short wait that the model asks for wins over it.

Codex still does not wake its agent when a command ends. `wake_on_agent_messages` is about messages of other agents, and off by default ([source][cx-feat]).

[cx-models]: https://github.com/openai/codex/blob/rust-v0.180.0/codex-rs/models-manager/models.json
[cx-ue]: https://github.com/openai/codex/blob/rust-v0.180.0/codex-rs/core/src/unified_exec/mod.rs
[cx-cfg]: https://github.com/openai/codex/blob/rust-v0.180.0/codex-rs/core/src/config/mod.rs
[cx-rt]: https://github.com/openai/codex/blob/rust-v0.180.0/codex-rs/code-mode-protocol/src/runtime.rs
[cx-spec]: https://github.com/openai/codex/blob/rust-v0.180.0/codex-rs/core/src/tools/handlers/shell_spec.rs
[cx-feat]: https://github.com/openai/codex/blob/rust-v0.180.0/codex-rs/features/src/lib.rs
[cx-31]: https://github.com/openai/codex/issues/13733#issuecomment-5561756372
[cx-lab]: https://github.com/renesugar/codex-usage-drain-lab/blob/ff70a5ad86c1538b61dbc1414ca93ffe731aa788/reports/20261002-waiting-inference-analysis.md
[cx-64090]: https://github.com/openai/codex/issues/64090
[cx-65870]: https://github.com/openai/codex/issues/65870

## 2. Codex is told to look every minute

In the same list of models, 13 of 15 carry the instruction to avoid "blocking sleep or wait calls longer than 60 seconds". Only `gpt-6.3-astra` and
`gpt-5.5` do not. Our block speaks against the harness's own words there. The newest three (`gpt-6.3-astra`, `gpt-6.2-sol`, `gpt-6.2-astra`) also have
an exception: when the user asks to wait until something is complete, the agent may wait as long as that takes. So the block should say it in that
form: the user asks you to wait until the job is done, however long it takes. Whether that helps was not measured.

## 3. Cursor is Grok Build

[Since 2026-11-30](https://grok.com/news/cursor-is-now-grok-build) the Cursor app is the desktop app of Grok Build, and `grok` is its program for the
terminal. The old addresses of the docs lead to docs.grok.com. For a newcomer both names are needed.

| | Desktop app | Terminal, `grok` |
|---|---|---|
| Reads | `AGENTS.md`, also in subfolders ([docs](https://docs.grok.com/build/agents-window/rules.md)) | `AGENTS.md` and `CLAUDE.md`, whole ([docs](https://docs.grok.com/build/features/project-rules.md)) |
| Sandbox | in Auto-review mode, the default; an allowlisted command runs outside it ([docs](https://docs.grok.com/build/agents-window/agent/security/run-modes.md)) | off by default ([docs](https://docs.grok.com/build/features/sandbox.md)) |
| Setting for qrun | the allowlist in the app, or `terminalAllowlist` in `~/.cursor/permissions.json`, which then replaces the one in the app ([docs](https://docs.grok.com/build/agents-window/reference/permissions.md)) | none needed by default |
| Wakes the agent | still not in the docs. A user counted 44 missed of about 111 with Grok Bot, a sister product, and says that the app has the same fault ([forum](https://forum.cursor.com/t/grok-bot-local-execution-background-shell-exits-but-agent-chat-often-not-woken-silent-miss/176625)) | yes ([guide in the source][gb-bg]) |
| Limit in the foreground | not in the docs | 2 minutes, 5 at most ([source][gb-bash]) |

What we say about the allowlist and Auto-review mode is still right.

[gb-bg]: https://github.com/xai-org/grok-build/blob/HEAD/crates/codegen/xai-grok-pager/docs/user-guide/20-background-tasks.md
[gb-bash]: https://github.com/xai-org/grok-build/blob/HEAD/crates/codegen/xai-grok-tools/src/implementations/grok_build/bash/mod.rs

## 4. Gemini CLI and Antigravity CLI

The [README of Gemini CLI](https://github.com/google-gemini/gemini-cli#readme) says that it is meant for companies with Gemini Code Assist; free
accounts and Google AI Pro and Ultra moved to Antigravity CLI on 2026-06-18. For Gemini CLI itself nothing changed: 5 minutes of silence, a
pseudo-terminal, `backgroundCompletionBehavior` `silent` ([docs](https://github.com/google-gemini/gemini-cli/blob/main/docs/reference/configuration.md)).
Our special cases for it stay right, for fewer people.

Antigravity CLI, not covered by us so far:

- **It wakes the agent** when a background command ends. The [changelog](https://github.com/google-antigravity/antigravity-cli/blob/main/CHANGELOG.md) has fixes for it in 1.2.16,
  1.5.8, 1.5.10 and 1.5.19. `run_command` can also ask for a notice while the command still runs (`NotificationTimeoutSeconds`, 1.5.17). For `qrun wait` that is only another turn.
- **It reads** `AGENTS.md` and `GEMINI.md` ([docs](https://antigravity.google/docs/rules)).
- **Its sandbox is on** in the mode `auto`, the default on private accounts where a sandbox is available ([permissions](https://antigravity.google/docs/permissions),
  [sandbox](https://antigravity.google/docs/sandbox)). There is no network in it, and folders that are not listed cannot be seen, so qrun will hardly reach its daemon. The setting is
  `"permissions": {"allow": ["command(qrun)"]}` in `~/.gemini/antigravity-cli/settings.json`; company accounts write `unsandboxed(qrun)`.
  The rule lets a command run outside without a question. The docs do not say that it always runs there: the agent may first try inside.
- A limit for commands in the foreground, and whether they get a terminal: not found.

## 5. Which file, and how much of it

| | Default file | What is cut |
|---|---|---|
| Claude Code | `CLAUDE.md`, else `AGENTS.md` | nothing found; under 200 lines advised ([docs](https://code.claude.com/docs/en/memory#agents-md)) |
| Codex | `AGENTS.md`, or `AGENTS.override.md` in its place; none in a project that is marked untrusted ([source][cx-md]) | 32 KiB for all files together; **the end is cut** ([docs](https://learn.chatgpt.com/docs/agent-configuration/agents-md)) |
| Grok Build | see part 3 | nothing in the terminal program |
| Gemini CLI | **`GEMINI.md` only**; `"context": {"fileName": ["AGENTS.md", "GEMINI.md"]}` in `settings.json` adds the other | nothing found |
| Antigravity CLI | `AGENTS.md`, `GEMINI.md` | **the end of a file over 24,000 bytes**; over 20,000 tokens in all, the largest files become a mere pointer |
| OpenCode | `AGENTS.md`, else `CLAUDE.md` ([docs](https://opencode.ai/v2/docs/rules/)) | nothing found |
| Copilot CLI | `AGENTS.md`, `CLAUDE.md`, `GEMINI.md`, `.github/copilot-instructions.md` ([docs](https://docs.github.com/en/copilot/how-tos/copilot-cli/customize-copilot/add-custom-instructions)) | nothing found |

The block has 2,639 bytes, so its own size is no problem. `(echo; qrun instructions) >> AGENTS.md` puts it at the end, though, and in a project with a very long
file that is the part that Codex and Antigravity leave out, for the agent without a sign.

[cx-md]: https://github.com/openai/codex/blob/rust-v0.180.0/codex-rs/core/src/agents_md.rs

## 6. Claude Code, OpenCode, Copilot CLI: still true

- **Claude Code**: 2 minutes, up to 10; into the background at the limit; the agent is woken; 30 minutes and at most 2 hours for background commands in unattended
  sessions; `excludedCommands` with `qrun *`, and a `cd` or a redirection keeps a call inside ([docs](https://code.claude.com/docs/en/tools-reference#background-commands),
  [settings](https://code.claude.com/docs/en/settings-reference#sandbox-excludedcommands)). `2>&1` does not.
- A **background subagent** there cannot stay in the foreground for long: since 2.1.318 its command moves to the background after 3 minutes. It is woken, which the first finding
  had left open: 2.1.352 fixes a case where that came late. The block holds.
- `Monitor` is no better way to wait: it ends after 5 minutes by default and 30 at most, and every line of output is a turn.
- **OpenCode**: 2 minutes, and a notice when a background command ends ([docs](https://opencode.ai/v2/docs/tools/)).
- **Copilot CLI**: the changelog speaks of a turn that starts when a background command finishes (1.0.129). No setting found that lets one command out of its sandbox for good; it
  offers a way out when the sandbox has blocked something.

## What this means for qrun

The block's rule is right: *if you are woken, start one wait and end your turn; if not, stay with it*. What it names for Codex is not enough, and its two lists
of harnesses are out of date. Both are in the program, so they should be right before the first release.

## Not checked

- Any harness in practice. Above all the snippet in part 1, and whether agents follow it.
- What qrun says inside the sandbox of Antigravity CLI. On Linux a sandbox can make a daemon start that dies with it ([daemon](../features/daemon.md)).
- Cline, Goose, Zed and others.
