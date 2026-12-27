---
title: Tell agents in Codex how to wait in one turn, and name the harnesses of today
status: done
milestone: 3. Released
priority: P1
area: docs
created: 2026-12-27
raised-by: agent
owner: loop-implementer
branch: 2026-12-27-block-for-the-harnesses-of-today
rejections: 0
---

## Problem

The block for agents (`src/instructions.md`, the same text in the README) tells an agent in Codex to look at its session "with `yield_time_ms` 300000". That does not
do what it is meant to. Nearly all of Codex's models call the shell from a small JavaScript program, `exec`, which hands the turn back after 30 seconds, whatever the call
inside asks for, and every later look after 10 unless told otherwise. So an agent that follows the block can still ask several times a minute, each time with its whole conversation. Agents that ask
again and again are the human's biggest complaint. With both limits set, one turn is enough for a wait of hours; two users have measured it.

The names are out of date as well: Cursor is called Grok Build since 2026-11-30, and private users of Gemini CLI were moved to Antigravity CLI, which wakes its agent. The block is
built into the program, so the first release would carry this.

Evidence, with links: `docs/research/2026-12-27-one-wait-in-one-turn.md`.

## Acceptance criteria

- [x] For Codex the block says how to wait in one turn: the limit of `exec` (`// @exec: {"yield_time_ms": ...}` as its first line) and a loop of `write_stdin` with
      300000 inside it. It also covers `wait`, whose own limit is 10 seconds, for an `exec` that was handed back all the same.
- [x] It says that the user wants the agent to wait until the job is done, however long that takes. Codex tells most of its models to avoid waits over 60 seconds, and
      the newest ones make an exception when the user asks for it.
- [x] The list of harnesses that wake the agent has Antigravity CLI. Gemini CLI stays in the other list. Where Cursor is named, Grok Build is too.
- [x] The settings for sandboxes, in the block or in the README's "Sandboxed agents", cover Antigravity CLI: `command(qrun)` under `permissions.allow` in
      `~/.gemini/antigravity-cli/settings.json`, `unsandboxed(qrun)` for company accounts. The agent asks its user and never sets it itself, as for the others.
- [x] The README's note on Cursor under "For agents" is true for Grok Build: the docs of the desktop app do not say that it wakes the agent, and a user reports that it often fails to.
- [x] Each changed statement was checked against the source or docs of that day, and the log says which. If nobody could run the Codex snippet in Codex, the log says so.
- [x] The block does not get longer than it needs to: the log has its size before (2,639 bytes) and after.
- [x] README and `src/instructions.md` are the same (`tests/docs.rs`), and `docs/knowledge.md`, "Harness-neutral instructions", names the harnesses as they are called now.

## Notes

- The snippet in the finding, part 1, was put together from the source of Codex 0.180.0 and was not run.
- A price to weigh: in Codex a message from a subagent does not interrupt such a long wait (Codex issue 64090).
- `docs/decisions/2026-12-24-gemini-cli-exceptions.md` is not touched: Gemini CLI itself behaves as before.

## Log

- 2026-12-27: filed by the research turn on agent harness conventions.
- 2026-12-27 (implementer): block, README ("Sandboxed agents", notes under "For agents") and `docs/knowledge.md` changed. Size of `src/instructions.md`: 2,639 bytes before,
  3,306 after (`wc -c`). About 240 of the 667 more are the snippet and its fence, the rest is mostly the setting for Antigravity CLI and what to do when `exec` comes back early.
  - **The snippet was not run in Codex, and Codex was not installed.** What was done: `node --check` on the text cut out of the block, and a run of it in node against
    a mock of the two calls that rejects unknown fields: job over at once, in the third look, failed with exit 3, and 144 looks (12 hours). Each time one result came out, with the exit code.
  - Checked in the source of Codex 0.180.0, the newest release (published 2026-12-23): first line `// @exec:` with JSON, only `yield_time_ms` and `max_output_tokens` allowed, no upper limit
    but the largest safe integer (`code-mode-protocol/src/description.rs`); 30 s for `exec` (`core/src/config/mod.rs`); 10 s for `wait`, with `cell_id` and
    `yield_time_ms` (`code-mode-protocol/src/runtime.rs`, `core/src/tools/code_mode/wait_handler.rs`); `exec_command` 10 s, 30 s at most, `write_stdin` without input 5 to 300 s
    (`core/src/unified_exec/mod.rs`); `cmd`, `session_id` (`core/src/tools/handlers/shell_spec.rs`). A look ends when the process ends, not at its output, and `session_id` is left out of
    the result then, which ends the loop (`core/src/unified_exec/process_manager.rs`, `core/src/tools/context.rs`).
  - What the finding had left open: the signal `preempt` is sent when the user writes something (`core/src/session/step_context.rs`; the feature `instant_interrupt` is on by default). So a user can
    interrupt the long wait. That a message from a subagent does not is from issue 64090, a report. Both are in the README.
  - Checked in `models.json` of the same release: 13 of 15 models are told to avoid waits over 60 seconds. `gpt-6.3-astra`, `gpt-6.2-sol` and `gpt-6.2-astra` have the exception "When the user asks you to wait
    or monitor through completion". The sentence in the block is close to those words. Whether models follow it was not tried.
  - Antigravity CLI: its changelog (up to 1.6.4) speaks of background tasks that wake the agent (1.5.10, 1.5.15). Its docs on permissions have `command(...)`, which covers a command inside and outside
    the sandbox, and `unsandboxed(...)` for business and enterprise accounts only. Not tried.
  - Gemini CLI: `backgroundCompletionBehavior` is still `silent` by default (its configuration docs, today).
  - Grok Build: the news of the new name, the docs on run modes and `permissions.json`, and the forum report were read today. For the desktop app the docs that were read say nothing of
    waking the agent, so the block names it under "unsure". The terminal program is not named: its public guide says that it wakes the agent, but is from 2026-09-29, before Cursor's
    harness went into it. An agent there goes by the condition itself, "if you are woken".
  - `@exec` is no import for Claude Code and Gemini CLI: the docs of both say that fenced code is skipped.
  - Claude Code, OpenCode, Copilot CLI: nothing changed in the block, not checked again after the finding of today.
  - Checks: `cargo build` and `cargo clippy --all-targets -- -D warnings && cargo fmt --check` clean; `scripts/q run -g heavy -- gtimeout 600 cargo test`: `qrun: task 946 ok (exit 0), waited 8m25s, ran 1m26s`, in the output shown: 256 passed, 0 failed. `target/debug/qrun instructions` prints the file byte for byte (`cmp`).
- 2026-12-27 (merger): closed. The review approved without changes. The block for agents (`src/instructions.md`, README) says how to wait in one turn in Codex, names Antigravity CLI and Grok Build,
  and the README and `docs/knowledge.md` follow. Checks on macOS after the rebase onto `main`: `cargo build`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check`, `cargo test --no-run`: exit 0;
  `scripts/q run -g heavy -- gtimeout 600 cargo test`: task 966 ok (exit 0), 397 passed, 0 failed. No Linux run here (text only; the CI runs Linux).
