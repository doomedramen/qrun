# `qrun instructions` prints the block for agents, from one file that the README repeats

| Field | Value |
|---|---|
| Date | 2026-12-26 |
| Made by | agent |
| Ticket | 2026-12-26-print-the-instructions-block.md |
| Status | to review |

## Decision

1. The command is `qrun instructions`. It takes no options.
2. It prints the block on stdout and nothing else: Markdown from its heading to its last line, without the code fence of the README.
   So `qrun instructions >> AGENTS.md` works. Exit 0.
3. It needs no daemon, no config file and no writable folder, so that it also works inside a sandbox, and starts nothing.
4. The text is one file, `src/instructions.md`, which is built into the program. The README shows the same text, and a test fails if they differ.
5. qrun writes into no file of a project and does not look for an older block. The README says to replace the old section after an upgrade.
6. The block is the same for every harness. What differs from one to another is said inside it.

## Why

1. [Knowledge](../knowledge.md), "Harness-neutral instructions", names it as the example.
2. to 5. Priority 3, simplicity, and "one fact lives in one place" ([docs](../README.md)). The file is under `src/` because the published crate holds
   nothing else.
6. A project has often one `AGENTS.md` for several harnesses.

## Alternatives considered

- `--harness NAME`: more text to keep true, and the caller has to know which to ask for.
- `qrun init`, which edits `AGENTS.md` by itself: a new feature, and it would write into a user's files.

## Consequences

The ticket writes `docs/features/instructions.md` from this. It cannot be there earlier, because `tests/docs.rs` wants a test named in each
feature doc.
