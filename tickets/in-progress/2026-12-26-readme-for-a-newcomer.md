---
title: Write the README for someone who has never seen the project
status: in-progress
milestone: 3. Released
priority: P1
area: docs
created: 2026-12-26
raised-by: agent
owner: loop-implementer
branch: 2026-12-26-readme-for-a-newcomer
rejections: 0
blocked-by: 2026-12-26-print-the-instructions-block.md, 2026-12-26-install-script.md, 2026-12-27-block-for-the-harnesses-of-today.md, 2026-12-27-block-says-a-build-disturbs-a-benchmark.md
---

## Problem

The milestone asks for a README "written for someone who has never seen the project" (`ROADMAP.md`). Today's has grown with every ticket. It
starts from pueue, installs from a checkout (`cargo install --path .`), explains macOS permissions, logouts and systemd before the first
example, and has a section on the old name. It is also the page on crates.io, where a published version cannot be changed.

## Acceptance criteria

- [ ] The first screen says, without knowledge of pueue: the problem (several agents on one machine run benchmarks or test suites at the same time
      and get wrong or slow results), what qrun does about it, and for whom. An example shows two callers and what each gets back.
- [ ] Then, in this order: install in one command (the script, and `cargo install --locked qrun`), a first job with its output, giving it to your agents
      (`qrun instructions`), the settings for sandboxes.
- [ ] The step after the install command is `qrun --version`, on a line of its own, with what to do if it is not found. A download that fails prints an error, but
      `curl ... | sh` still ends with exit 0, so an agent or a Dockerfile takes it for done.
- [ ] A table with a line for each harness (Claude Code, Codex, Grok Build, which was Cursor until 2026-11-30, Antigravity CLI, Gemini CLI, OpenCode, Copilot CLI): the file the block goes into, the sandbox
      setting if there is one, and whether it wakes the agent when a wait ends. Each entry is from the current docs of the
      harness or was tried; the log says which. What is not known is called that.
- [ ] It says that Gemini CLI reads only `GEMINI.md` unless `context.fileName` in its settings names `AGENTS.md`, and that in a very long `AGENTS.md` the block belongs near the
      top: Codex cuts what goes over 32 KiB in all, Antigravity CLI over 24,000 bytes in a file, and both cut the end, which is where `>>` puts it.
- [ ] It says why an agent should wait and not poll, which is what the human's agents got wrong most.
- [ ] A person who wants trustworthy benchmarks finds, in at most five lines near the block for agents: the queue keeps jobs apart, not what runs beside it, and one
      build of another agent can double a benchmark's time, so in a project that benchmarks tell all agents to queue their builds too; let two versions take turns in one
      job (A B A B), because `hyperfine A B` finishes A before it starts B; on a Mac, Low Power Mode is off (battery alone did no harm in the one test found).
      It agrees with the block, which `2026-12-27-block-says-a-build-disturbs-a-benchmark.md` changes, and does not repeat it word for word.
- [ ] The commands, groups and settings stay complete, in the README or in a page it links to. No fact is in two places, except the block for agents.
      Nothing true today is lost: the log names where each section went.
- [ ] The section "Renamed from agentq" is gone.
- [ ] It says on which systems qrun is tested, how to upgrade, how to remove it (the binary, the daemon, its folders), and that `qrun` in an active
      Python environment with Qlib is another program (`tickets/needs-input/2026-12-26-keep-the-name-qrun.md`, or where that ticket is now).
- [ ] A short paragraph on when something else fits better, with pueue and task-spooler, and `qex`, which shares cores and memory
      out among agents. Fair and checked against their own pages.
- [ ] One line says where bugs and ideas go: a GitHub issue at https://github.com/doomedramen/qrun/issues, with the version, the system and the steps, and nothing
      private from the project it was found in; an agent asks its human before it posts. Not in the block for agents, which stays short.
- [ ] Every link works on crates.io: none is relative.
- [ ] Every command and output in it was run with the build of the branch. The ones that need the release (the script's address, crates.io)
      are listed in the log for `2026-12-26-rehearse-the-release.md`.
- [ ] A fresh agent that gets only the README installs qrun from a local build, runs a job, waits for one and puts the block into a project.
      Where it had to guess is mended. The log has its questions.

## Notes

- `docs/goals.md`, "What qrun is", "The goal", "Who uses it"; `docs/research/2026-12-26-a-day-with-only-the-readme.md`.
- `src/instructions.md` holds the text of the block; its content is not changed here.
- `qex`: https://github.com/stephenc/qex, first published in August 2026, aimed at the same people.
- The table can start from `docs/research/2026-12-27-one-wait-in-one-turn.md`, parts 3 to 6, which has a source for each entry.
- The numbers for the lines on benchmarks are in `docs/research/2026-12-27-a-build-beside-the-benchmark.md`.
- What sets the others apart is in `docs/research/2026-12-26-other-queues-for-agents.md`, part 1: `qex` and `busybee` share out cores and memory, so
  builds overlap on purpose, and so do two benchmarks unless each claims the whole machine; in qrun one job runs at a time. The best known is probably Block's
  `agent-task-queue` (an MCP server; agents ask again every 30 seconds). Check their pages again before the release.

## Log

- 2026-12-26: filed while preparing milestone 3. No ticket covered the README as a whole.
- 2026-12-26: facts on other tools for the paragraph "something else fits better" added to the notes, from the research turn on job queues.
- 2026-12-27: criterion on `qrun --version` after the install added by the research turn on CLI release practice (`docs/research/2026-12-27-a-strangers-first-install.md`, part 1).
- 2026-12-27: the harnesses in the table brought up to date, a criterion on `GEMINI.md` and long files added, and blocked by the ticket that corrects the block, by the research turn on
  agent harness conventions (`docs/research/2026-12-27-one-wait-in-one-turn.md`).
- 2026-12-27: criterion on trustworthy benchmarks added by the research turn on benchmark isolation (`docs/research/2026-12-27-a-build-beside-the-benchmark.md`).
- 2026-12-27: blocked by the ticket that puts the advice on builds and comparisons into the block (the human, 2026-12-27).
- 2026-12-28 (orchestrator): criterion on where bugs and ideas go added, after the human's decision.
