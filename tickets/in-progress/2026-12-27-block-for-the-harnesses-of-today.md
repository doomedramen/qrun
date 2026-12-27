---
title: Tell agents in Codex how to wait in one turn, and name the harnesses of today
status: in-progress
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

- [ ] For Codex the block says how to wait in one turn: the limit of `exec` (`// @exec: {"yield_time_ms": ...}` as its first line) and a loop of `write_stdin` with
      300000 inside it. It also covers `wait`, whose own limit is 10 seconds, for an `exec` that was handed back all the same.
- [ ] It says that the user wants the agent to wait until the job is done, however long that takes. Codex tells most of its models to avoid waits over 60 seconds, and
      the newest ones make an exception when the user asks for it.
- [ ] The list of harnesses that wake the agent has Antigravity CLI. Gemini CLI stays in the other list. Where Cursor is named, Grok Build is too.
- [ ] The settings for sandboxes, in the block or in the README's "Sandboxed agents", cover Antigravity CLI: `command(qrun)` under `permissions.allow` in
      `~/.gemini/antigravity-cli/settings.json`, `unsandboxed(qrun)` for company accounts. The agent asks its user and never sets it itself, as for the others.
- [ ] The README's note on Cursor under "For agents" is true for Grok Build: the docs of the desktop app do not say that it wakes the agent, and a user reports that it often fails to.
- [ ] Each changed statement was checked against the source or docs of that day, and the log says which. If nobody could run the Codex snippet in Codex, the log says so.
- [ ] The block does not get longer than it needs to: the log has its size before (2,639 bytes) and after.
- [ ] README and `src/instructions.md` are the same (`tests/docs.rs`), and `docs/knowledge.md`, "Harness-neutral instructions", names the harnesses as they are called now.

## Notes

- The snippet in the finding, part 1, was put together from the source of Codex 0.180.0 and was not run.
- A price to weigh: in Codex a message from a subagent does not interrupt such a long wait (Codex issue 64090).
- `docs/decisions/2026-12-24-gemini-cli-exceptions.md` is not touched: Gemini CLI itself behaves as before.

## Log

- 2026-12-27: filed by the research turn on agent harness conventions.
