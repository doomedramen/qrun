---
title: Put right what the README and docs/agents.md say about grok, unattended runs and other harnesses
status: in-progress
milestone: 3. Released
priority: P2
area: docs
created: 2026-12-29
raised-by: agent
owner: loop-implementer
branch: 2026-12-29-what-the-docs-say-about-harnesses
rejections: 0
---

## Problem

Checked against the docs and sources of the harnesses as of 2026-12-29 (`docs/research/2026-12-29-harnesses-that-kill-a-wait.md`, which has a link for
each fact). Most of what we say holds. This does not:

1. **`grok` wakes its agent: not known any more.** The table in `README.md` says "yes", and `docs/agents.md`, "Each harness", says that it "does wake the agent" and links to a
   guide. The guide is of the program before 2026-11-30. Since then `grok` 2.x runs on the harness of the app, and its docs promise no waking.
2. **Unattended runs are left out.** `copilot -p` waits 10 minutes at most for commands in the background and then leaves. `claude -p` with its prompt as text stops them after 10 minutes, other
   unattended sessions of Claude Code after 30. The block tells both agents to wait in the background, so a longer job ends unread.
3. **Harnesses that many use are not named.** "Another one ... waits in the foreground if it is not sure" is right, but Goose, Kilo Code and Cline's CLI kill
   such a wait after 5 minutes, 2 minutes and 30 seconds. A reader who uses one learns that nowhere.
4. **Sandboxes**: nothing on Zed, where no setting lets out qrun alone, nor on Devin CLI, where one does. For Copilot CLI it is left out that a command in the background, as our
   block asks for, cannot be sandboxed: Copilot asks, and then runs it outside.

## Acceptance criteria

- [ ] `README.md`, the table: `grok` has "not known" under "Wakes the agent when a wait ends".
- [ ] `docs/agents.md`, "Each harness": the sentence on `grok` says the same, and the link to the old guide is gone.
- [ ] `docs/agents.md` says in a few lines what an unattended run does with a long wait in Claude Code and Copilot CLI, and names the variables that raise it:
      `BASH_DEFAULT_TIMEOUT_MS`, `BASH_MAX_TIMEOUT_MS`, `COPILOT_TASK_WAIT_TIMEOUT_SECONDS`.
- [ ] `docs/agents.md`, "Another one", says which are woken or have no limit (VS Code, Crush, Kiro, Devin CLI; Pi, Zed), and that in Goose and Kilo Code the agent has to give
      the wait a long limit (`timeout_secs`, `timeout`). It says that Cline's CLI ends each command after 30 seconds. At most 10 lines.
- [ ] `docs/agents.md`, "What the sandbox settings open", has a line each on Zed and Devin CLI, and the Copilot line is completed.
- [ ] The block (`src/instructions.md`) is not changed: its rules hold for all of these.

## Notes

- The links to use are at the end of the finding. Check the pages again if this is worked more than some weeks after 2026-12-29.
- No harness was run. Write "its docs say" where it matters, not "tested".
- `README.md` and `docs/agents.md` change together ([docs/README.md](../../docs/README.md), "Writing a doc").

## Log

- 2026-12-29: filed from research turn 140.
