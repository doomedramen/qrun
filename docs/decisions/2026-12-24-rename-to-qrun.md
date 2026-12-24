# The tool is renamed from agentq to qrun, in milestone 1

| Field | Value |
|---|---|
| Date | 2026-12-24 |
| Made by | human |
| Ticket | 2026-12-24-rename-to-qrun.md |
| Status | accepted |

## Decision

Crate, binary and project are called `qrun`. The rename is built first in milestone 1,
so that every later ticket uses the final name. In the same answer: pueue 4.0.0 and
newer is supported, and the licence is MIT.

Decided by an agent from the docs, for the human to review: the rename covers the
message prefix (`qrun:`), the environment variables (`QRUN_GROUP`, `QRUN_CONFIG`,
`QRUN_HOME`, `QRUN_PUEUE`) and the directories (`~/.config/qrun`, `~/.cache/qrun`).
The old names are not read as a fallback (priority 3, simplicity: v0.1.0 was never
released, so there is one user to migrate).

## Why

Research on 2026-12-24 found the crate name `agentq` taken on crates.io by a library
in the same niche. `qrun` was free on crates.io and Homebrew that day.

## Alternatives considered

- Crate `agentq-cli` with binary `agentq`; skipping crates.io: not taken.
- Other names offered: agentqueue, turnq, onerun.
- Renaming at milestone 3: not taken, to avoid doing docs and messages twice.

## Consequences

On this machine the installed `agentq` binary, its config and its logs keep working
until the human installs `qrun` and moves `~/.config/agentq/config.toml`. The loop's
queue prefix is settled by the later decision
[dogfood the queue](2026-12-24-dogfood-the-queue.md). The GitHub repository was renamed to `doomedramen/qrun` by the human on 2026-12-24;
the project folder is theirs to
rename. The sibling project `../the_loop` names agentq in four places (`README.md`
line 70, `skills/loop-init/SKILL.md` line 48, and two comments in
`skills/loop-init/templates/config.toml`); the human raised this on 2026-12-24. They
are changed to `qrun` once the renamed binary is installed, not before, and not by a
loop agent: that repository is outside this project. PyPI, npm and trademarks were not checked for `qrun`.
