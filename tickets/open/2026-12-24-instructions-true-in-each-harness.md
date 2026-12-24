---
title: Make the agent instructions true in every harness they name, and in its sandbox
status: open
milestone: 3. Released
priority: P1
area: docs
created: 2026-12-24
raised-by: agent
owner: unassigned
branch:
rejections: 0
---

## Problem

The instructions block in the README ("For agents") tells every agent to start `qrun wait ID` in the
background, because "you are notified when it finishes", and to "stop and let the one wait wake you".
Codex and, by default, Gemini CLI do not wake an agent. One that does as the block says ends its turn, and
nobody reads the result of the job.

The block also says that a wait that has gone quiet is still running. Claude Code stops a background
command at a time limit in unattended sessions, and when the foreground subagent that started it ends.
Then a new wait is needed, and the block forbids it.

`docs/knowledge.md`, "Harness-neutral instructions", puts instructions for Claude Code, Codex, Cursor and
others in scope for this milestone. Evidence: `docs/research/2026-12-24-waiting-in-each-harness.md`.

The block also says nothing about sandboxes. Those of Claude Code and Codex keep qrun from its daemon, and
only the README says what to do. The human chose on 2026-12-24 that the block explains it
(`docs/decisions/2026-12-24-review-pack-recommendations.md`, 7).

## Acceptance criteria

- [ ] The block (in the README, and printed by the planned command) says what to do where the harness
      wakes the agent, and what to do where it does not: Codex, Gemini CLI.
- [ ] It says that a job is not harmed when its `run` or `wait` is stopped, and that `qrun wait ID` is then
      started again. It still forbids a second wait beside one that runs.
- [ ] It warns a subagent not to end its turn while its wait runs, unless its harness wakes it.
- [ ] It explains how qrun is let out of the sandbox of Claude Code, Codex and Cursor. The agent asks its
      user for that setting and does not change it itself, because it opens a lot
      (`docs/features/daemon.md`, "Sandboxed agents").
- [ ] It says to call `qrun run -C DIR -- CMD` as a plain command, with no `cd` and no redirection in the same
      call, because those keep it in the sandbox.
- [ ] The README says that Claude Code reads `AGENTS.md` only where there is no `CLAUDE.md`, and how to
      import it.
- [ ] Each statement about a harness was checked against its current docs, or by running it, and the
      ticket log says which. Cursor's behaviour was not documented on 2026-12-24.
- [ ] The block is no longer than it is now, or the log says why it has to be.

## Notes

A wording to start from, for the bullets on `run` and on one wait per task:

> - For a wait that does not fit your harness's limit for one command: `qrun submit -- CMD...` prints a
>   task id, then `qrun wait ID`. If your harness tells you when a background command ends (Claude Code,
>   OpenCode, Copilot CLI), start that wait once in the background and stop. If it does not (Codex,
>   Gemini CLI), stay in your turn: in Codex look at that one session with the longest `yield_time_ms`; in
>   Gemini CLI run the wait in the foreground.
> - One wait per task. A quiet wait is still running. Only if your harness says that it was stopped, start
>   `qrun wait ID` again: the job goes on without it.

Check the times again before the release: these harnesses change every few weeks.

## Log

- 2026-12-24: filed from the research turn on agent harness conventions.
- 2026-12-24: the sandbox added, from the human's answers to the review pack of milestone 1.
