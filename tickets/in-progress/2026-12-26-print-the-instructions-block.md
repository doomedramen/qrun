---
title: Add `qrun instructions`, which prints the block for agents
status: in-progress
milestone: 3. Released
priority: P1
area: cli
created: 2026-12-26
raised-by: agent
owner: loop-implementer
branch: 2026-12-26-print-the-instructions-block
rejections: 0
blocked-by: 2026-12-24-instructions-true-in-each-harness.md, 2026-12-24-say-that-groups-overlap.md
---

## Problem

The milestone asks for a command that prints the instructions for agents (`ROADMAP.md`; `docs/knowledge.md`, "Harness-neutral instructions").
Today the block is only in the README, so whoever has installed the binary has to find the repository to get it.

## Acceptance criteria

The behaviour is decided in `docs/decisions/2026-12-26-qrun-instructions-prints-the-block.md`.

- [ ] `qrun instructions` prints the block and nothing else on stdout, nothing on stderr, and exits 0.
- [ ] It works with no daemon, with a `QRUN_HOME` that cannot be written to and with a broken config file, and starts no daemon.
- [ ] A reader that closes early (`| head -1`) causes no panic, as with the other commands.
- [ ] The text is in `src/instructions.md`. The README shows the same, and a test fails if a line differs.
- [ ] `--help` names the command in one line that a person without any knowledge of qrun understands.
- [ ] The README says how to use it: `qrun instructions >> AGENTS.md`, and to replace the old section after an upgrade.
- [ ] `docs/features/instructions.md` describes it, with "Works when", and is in the list of features in `docs/knowledge.md`. `docs/architecture.md`
      has the file.

## Notes

- It is blocked by the two tickets that change the text of the block, so that the text moves once.
- Which file each harness reads belongs to `2026-12-26-readme-for-a-newcomer.md`.

## Log

- 2026-12-26: filed while preparing milestone 3. No ticket covered the command.
