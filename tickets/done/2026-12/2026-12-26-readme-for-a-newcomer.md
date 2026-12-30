---
title: Write the README for someone who has never seen the project
status: done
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

- [x] The first screen says, without knowledge of pueue: the problem (several agents on one machine run benchmarks or test suites at the same time
      and get wrong or slow results), what qrun does about it, and for whom. An example shows two callers and what each gets back.
- [x] Then, in this order: install in one command (the script, and `cargo install --locked qrun`), a first job with its output, giving it to your agents
      (`qrun instructions`), the settings for sandboxes.
- [x] The step after the install command is `qrun --version`, on a line of its own, with what to do if it is not found. A download that fails prints an error, but
      `curl ... | sh` still ends with exit 0, so an agent or a Dockerfile takes it for done.
- [x] A table with a line for each harness (Claude Code, Codex, Grok Build, which was Cursor until 2026-11-30, Antigravity CLI, Gemini CLI, OpenCode, Copilot CLI): the file the block goes into, the sandbox
      setting if there is one, and whether it wakes the agent when a wait ends. Each entry is from the current docs of the
      harness or was tried; the log says which. What is not known is called that.
- [x] It says that Gemini CLI reads only `GEMINI.md` unless `context.fileName` in its settings names `AGENTS.md`, and that in a very long `AGENTS.md` the block belongs near the
      top: Codex cuts what goes over 32 KiB in all, Antigravity CLI over 24,000 bytes in a file, and both cut the end, which is where `>>` puts it.
- [x] It says why an agent should wait and not poll, which is what the human's agents got wrong most.
- [x] A person who wants trustworthy benchmarks finds, in at most five lines near the block for agents: the queue keeps jobs apart, not what runs beside it, and one
      build of another agent can double a benchmark's time, so in a project that benchmarks tell all agents to queue their builds too; let two versions take turns in one
      job (A B A B), because `hyperfine A B` finishes A before it starts B; on a Mac, Low Power Mode is off (battery alone did no harm in the one test found).
      It agrees with the block, which `2026-12-27-block-says-a-build-disturbs-a-benchmark.md` changes, and does not repeat it word for word.
- [x] The commands, groups and settings stay complete, in the README or in a page it links to. No fact is in two places, except the block for agents.
      Nothing true today is lost: the log names where each section went.
- [x] The section "Renamed from agentq" is gone.
- [x] It says on which systems qrun is tested, how to upgrade, how to remove it (the binary, the daemon, its folders), and that `qrun` in an active
      Python environment with Qlib is another program (`tickets/done/2026-12/2026-12-26-keep-the-name-qrun.md`, or where that ticket is now).
- [x] A short paragraph on when something else fits better, with pueue and task-spooler, and `qex`, which shares cores and memory
      out among agents. Fair and checked against their own pages.
- [x] One line says where bugs and ideas go: a GitHub issue at https://github.com/doomedramen/qrun/issues, with the version, the system and the steps, and nothing
      private from the project it was found in; an agent asks its human before it posts. Not in the block for agents, which stays short.
- [x] Every link works on crates.io: none is relative.
- [x] Every command and output in it was run with the build of the branch. The ones that need the release (the script's address, crates.io)
      are listed in the log for `2026-12-26-rehearse-the-release.md`.
- [x] A fresh agent that gets only the README installs qrun from a local build, runs a job, waits for one and puts the block into a project.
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
- 2026-12-28 (implementer): the README is new, with three pages behind it, `docs/using.md`, `docs/agents.md` and `docs/installing.md`
  ([decision](../../../docs/decisions/2026-12-28-the-readme-has-three-pages-behind-it.md), agent-made).
  - **Where the old sections went.** What it does, Install, Upgrade: README, the depth (daemon, macOS permissions, logouts, systemd, `cp`, old daemons) in `installing.md`.
    Commands, Behaviour notes, Groups, `QRUN_*`: `using.md`. Sandboxed agents, For agents: the settings and the table in the README, what they open and the notes on each
    harness in `agents.md`. The block: README, unchanged. "Renamed from agentq": gone.
  - **Numbers.** 3.0 s, 5.8 s, 5.9 s, 3.1 s, 3.0 s: `milestones/1-agreed-behaviour/REPORT.md`, number 9. The demo was not run again (it loads every core).
    1.3 to 2.2 times: `docs/research/2026-12-27-a-build-beside-the-benchmark.md`.
  - **Outputs.** The two callers and the first job were run with the build of this branch and a `QRUN_HOME` of their own; the script is a loop of 3 seconds in awk. Only
    the folder of the logs was replaced by `/Users/me/.cache/qrun/logs`. Also run: `submit`, `wait`, `status`, `log`, `cancel` (an ID that does not exist), `--tail`, `-C`, the A B A B line, `(echo; qrun instructions)`, and
    `curl ... | sh` with an address that refuses: an error from curl, exit 0.
  - **The table**, each page read on 2026-12-28: Claude Code (code.claude.com: memory, tools-reference, settings-reference; sandbox off unless set); Codex 0.180.0
    (docs on AGENTS.md, rules and sandboxing; source `agents_md.rs`, which cuts the end, and `features/src/lib.rs`: nothing wakes the agent when a command ends);
    Antigravity CLI 1.6.4 (docs on permissions, rules and sandbox; changelog: "background-task wakeups"); Grok Build (docs on rules, run modes, project rules and
    sandbox; guide on background tasks; the app: not known, as in the research of 2026-12-27); Gemini CLI (`configuration.md`: `silent`, `context.fileName`; README);
    OpenCode v2 (rules, tools); Copilot CLI 1.0.129 (custom instructions, local sandbox settings, changelog: a turn starts when a background command finishes). No harness was run.
  - **Other tools**, their own pages on 2026-12-28: qex, busybee (runs a command that it does not know alone, which the research did not say), agent-task-queue, pueue, Task Spooler; Qlib's `pyproject.toml` has the command `qrun`.
  - **Links.** All answer with 200 but four: `releases/latest/download/install.sh` (there is no release yet) and the three new pages, which are on GitHub after the merge.
  - **The fresh agent** (Haiku, only the README, its own home and `QRUN_HOME`, `install.sh` from a folder of local archives) installed qrun, ran a job, submitted and waited for one with 2 commands,
    saw "1 ahead" and added the block. It asked or guessed: what the group `heavy` is; whether to edit the shell's file for `PATH`; how to replace the block after an upgrade; how
    to see that the queue is empty; how to write A B A B; why `submit` prints a line before the number. All six are mended in the README. Left as they are: whether its Codex has `exec` and how long Gemini
    CLI lets a command run, which the block and `docs/agents.md` cover. No second round: the changes were single sentences.
  - **For `2026-12-26-rehearse-the-release.md`**, not possible before the release: the `curl ... | sh` line with the public address; `cargo install --locked qrun`; the README as crates.io shows it
    (tables, links); "Remove" with the real folders and `cargo uninstall qrun` (here it was tried with a `QRUN_HOME`: the daemon ended, nothing was left but launchd's entry); the upgrade with
    the install command while a job runs, as a user does it.
  - **Checks.** `scripts/q run -g heavy -- gtimeout 600 cargo test`, first run: 256 passed, 1 failed, `a_job_does_not_go_on_while_it_is_ended`, "not started" in its preparation. The cause is not
    known; ticket `2026-12-28-a-test-gives-up-before-its-job-has-started.md`. Then the branch was rebased onto `main` (0e7a924), which has the columns PROJECT and DIR that `docs/using.md` names, and
    the whole suite was run once more on the result: exit 0. `cargo build`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check`: exit 0.
- 2026-12-29 (implementer): review verdict: approve with changes. All points are done.
  - Must change: (1) facts in two places: the 10 minutes, the command that adds the block and the `kill` stand in one of the four files only, and point 3 of the decision says what the README may sum up;
    (2) a blocked command *usually* queues nothing; (3) the example of the header line is back in `docs/using.md`.
  - Smaller: "That text, the block"; the place of Grok Build's allowlist, read on its page on run modes ("Settings > Agents > Approvals & Execution"); the link to the section on replacing the block;
    how to run the demo; the exit codes of a stopped wait, from `docs/features/run.md`.
  - The demo was run as the README gives it, through the queue: `scripts/q run -g heavy -- scripts/overlap-demo.sh "$(command -v qrun)"`, exit 0: alone 2.9 s, directly 10.0 s and 10.0 s,
    through qrun 3.1 s and 3.0 s. The README keeps the numbers of milestone 1 (5.8 s and 5.9 s directly), the smaller difference of the two runs.
  - `cargo test --test docs` and `cargo fmt --check`: exit 0. No full suite, because only text changed; the merger runs it.
- 2026-12-29 (merger): merged. What changed: the README is written for a newcomer, with `docs/using.md`, `docs/agents.md` and `docs/installing.md` behind it; a few lines
  in `tests/integration.rs` follow. Review verdict: approve with changes, done in the last commit. Checks after the rebase onto `main` (52f6543):
  `cargo build`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check` exit 0 on macOS and on Linux;
  `scripts/q run -g heavy -- gtimeout 600 cargo test` on macOS exit 0; `cargo test` in the OrbStack machine, `timeout 600`, through the queue, exit 0.
  No change in `src/`, `Cargo.toml` or `Cargo.lock`, so nothing was installed.
