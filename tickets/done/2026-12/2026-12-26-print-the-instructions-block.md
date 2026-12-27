---
title: Add `qrun instructions`, which prints the block for agents
status: done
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

- [x] `qrun instructions` prints the block and nothing else on stdout, nothing on stderr, and exits 0.
- [x] It works with no daemon, with a `QRUN_HOME` that cannot be written to and with a broken config file, and starts no daemon.
- [x] A reader that closes early (`| head -1`) causes no panic, as with the other commands.
- [x] The text is in `src/instructions.md`. The README shows the same, and a test fails if a line differs.
- [x] `--help` names the command in one line that a person without any knowledge of qrun understands.
- [x] The README says how to use it: `qrun instructions >> AGENTS.md`, and to replace the old section after an upgrade.
- [x] `docs/features/instructions.md` describes it, with "Works when", and is in the list of features in `docs/knowledge.md`. `docs/architecture.md`
      has the file.

## Notes

- It is blocked by the two tickets that change the text of the block, so that the text moves once.
- Which file each harness reads belongs to `2026-12-26-readme-for-a-newcomer.md`.

## Log

- 2026-12-26: filed while preparing milestone 3. No ticket covered the command.
- 2026-12-27 (implementer): built as decided, no new decision.
  - `src/instructions.md` was cut out of the README by a script. `cmp` with the block in the README of `main`: no difference, so no word changed.
    `cargo package --list` has the file.
  - `src/main.rs` prints it, before anything looks at a queue. The line about a `HOME` of another user is left out for this command, because
    stderr stays empty; `docs/features/daemon.md` says so.
  - `README.md`: how to add the block and how to replace it, under "For agents". "Upgrade" said "nothing else" is needed; it now
    points there. The heading of the block from the time of agentq is named too, because it differs.
  - New `docs/features/instructions.md`; `docs/knowledge.md` and `docs/architecture.md` name it.
  - By hand, with a broken config file and a `QRUN_HOME` in a folder of mode 0500: exit 0, stdout the same as the file, 0 bytes on stderr, the
    folder still empty. The same text under `sandbox-exec` without writes and network. `qrun instructions | head -1`: both exit 0, no message.
    `qrun instructions --x`: usage error, exit 125.
  - `cargo build`, `cargo clippy --all-targets -- -D warnings && cargo fmt --check`: exit 0. `scripts/q run -g heavy -- cargo test`:
    `task 872 ok (exit 0)`, ran 1m22s.
  - With one word of the block in the README changed, `cargo test --test docs` (task 876) failed as it should: `line 29 of the block differs`, with
    both lines. Undone after that.
- 2026-12-27 (implementer): from the review: the README's command is now `(echo; qrun instructions) >> AGENTS.md`, so that the heading gets a line of its own.
  Tried in sh, bash and zsh with a last line without newline, with one, and with no file. `scripts/q run -g heavy -- cargo test --test docs`: `task 882 ok (exit 0)`.
- 2026-12-27, merger: closed. `qrun instructions` prints the block for agents. The review verdict was approve, with the changes asked for made. Checked on all four branches stacked on `main`: `cargo build`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check` and `cargo test --no-run` exit 0 at each step; on the top, `scripts/q run -g heavy -- cargo test` exit 0 (task 883, integration 231 passed) and on Linux (OrbStack) clippy and `cargo test` exit 0 (task 884, integration 233 passed).
