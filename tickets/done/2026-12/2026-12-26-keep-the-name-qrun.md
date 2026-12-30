---
title: Decide whether the name stays qrun, now that a known tool has a command of that name
status: done
milestone: 3. Released
priority: P1
area: release
created: 2026-12-26
raised-by: agent
owner: unassigned
branch:
rejections: 0
---

## Problem

You chose `qrun` on 2026-12-24, when it was free on crates.io and Homebrew. It still is (looked up on 2026-12-26). PyPI and npm had not been
looked at. After the first publish a change of name is hard.

- **Qlib of Microsoft installs a command called `qrun`** (51,000 stars on GitHub, about 38,000 downloads a month). Who has a Python
  environment with Qlib active gets that `qrun` and not ours.
- PyPI has a small `qrun` that also queues commands (36 downloads a month, last version from 2024). npm has a library `qrun` without a command.

## Question

Does the name stay `qrun`?

1. **Keep** (recommended). The names we need are free, the clash happens only inside an active Qlib environment, and the README will say so in a
   sentence. All text, settings and projects use the name already.
2. **Another name**, which you write as the answer. It is changed everywhere before the release, as from agentq to qrun.

Answer with "keep" or the new name.

## Answer

Keep qrun. (The human, 2026-12-30.)

## Notes

- `docs/decisions/2026-12-24-rename-to-qrun.md`. Qlib's command: `[project.scripts]` in its `pyproject.toml`.
- Nothing but the release itself waits for this.

## Log

- 2026-12-26: filed while preparing milestone 3. Trademarks were not looked up.
- 2026-12-30: answered by the human: keep. Recorded in `docs/decisions/2026-12-30-the-name-stays-qrun.md`.
