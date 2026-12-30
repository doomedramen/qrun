---
title: Put right what the README and docs/agents.md say about grok, unattended runs and other harnesses
status: done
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

- [x] `README.md`, the table: `grok` has "not known" under "Wakes the agent when a wait ends".
- [x] `docs/agents.md`, "Each harness": the sentence on `grok` says the same, and the link to the old guide is gone.
- [x] `docs/agents.md` says in a few lines what an unattended run does with a long wait in Claude Code and Copilot CLI, and names the variables that raise it:
      `BASH_DEFAULT_TIMEOUT_MS`, `BASH_MAX_TIMEOUT_MS`, `COPILOT_TASK_WAIT_TIMEOUT_SECONDS`.
- [x] `docs/agents.md`, "Another one", says which are woken or have no limit (VS Code, Crush, Kiro, Devin CLI; Pi, Zed), and that in Goose and Kilo Code the agent has to give
      the wait a long limit (`timeout_secs`, `timeout`). It says that Cline's CLI ends each command after 30 seconds. At most 10 lines.
- [x] `docs/agents.md`, "What the sandbox settings open", has a line each on Zed and Devin CLI, and the Copilot line is completed.
- [x] The block (`src/instructions.md`) is not changed: its rules hold for all of these.

## Notes

- The links to use are at the end of the finding. Check the pages again if this is worked more than some weeks after 2026-12-29.
- No harness was run. Write "its docs say" where it matters, not "tested".
- `README.md` and `docs/agents.md` change together ([docs/README.md](../../docs/README.md), "Writing a doc").

## Log

- 2026-12-29: filed from research turn 140.
- 2026-12-30: done, docs only. Every new statement was checked again today against the harness's own docs or source on `main`; the links are in `docs/agents.md`. No harness was run.
  - `grok`: the page on background tasks still says only that the agent collects the output when needed. "Not known" in `README.md` and `docs/agents.md`, the old guide is gone.
    The line under the table now reads "Not woken, or not known", since the block has both wait in the foreground.
  - New section "Unattended runs". It gives one value to set above the longest wait, so that the one wait is not cut. Claude Code: `BASH_DEFAULT_TIMEOUT_MS` above 2 hours raises
    the maximum too, and is also the limit in the foreground. Copilot CLI: 600 seconds by default.
  - "Another one": 9 lines. Goose 300 seconds, Kilo Code 2 minutes, Cline's CLI 30 seconds, each read in the source. In Cline's CLI no wait can last and no setting was found,
    so the text says that it does not fit long jobs, in place of telling the agent to start the wait again and again.
  - Sandboxes: Zed and Devin CLI added, Copilot completed. Not in the finding: the docs of Devin CLI say that its exclusions do not hold in a persistent shell (interactive sessions), and
    Copilot refuses a background command if "Allow sandbox bypass" is off.
  - The block (`src/instructions.md`) is unchanged.
  - Evidence: `cargo test --test docs`: 5 passed, 0.7 s (55 s with the build). No code changed, so the full suite is left to the merger.
- 2026-12-30: four changes from the review, all in `docs/agents.md`: the variables that raise the limit in Goose and Kilo Code, the one for a background subagent in `claude -p`, a clearer
  sentence on Devin CLI, and a link to the finding. The names were checked first: `GOOSE_DEFAULT_EXTENSION_TIMEOUT` in Goose's `config/base.rs`,
  `KILO_EXPERIMENTAL_BASH_DEFAULT_TIMEOUT_MS` in Kilo Code's `effect/runtime-flags.ts` (both `main`), `CLAUDE_CODE_PRINT_BG_WAIT_CEILING_MS` in the docs of Claude Code.
  `cargo test --test docs`: 5 passed, under 1 s.
- 2026-12-30, merger: closed. README.md and docs/agents.md now say what the harnesses do about grok, unattended runs, limits of a wait and sandboxes. Review: approved. Checks: build, clippy, fmt and the full suite on macOS and Linux, on the top of the stack this was merged with.
