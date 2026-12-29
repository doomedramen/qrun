---
title: Cut long worktree names in `status` so that they stay apart
status: in-progress
milestone: 3. Released
priority: P3
area: cli
created: 2026-12-28
raised-by: agent
owner: loop-implementer
branch: 2026-12-28-cut-worktree-names-look-alike
rejections: 0
---

## Problem

`fmt::cell_path` (`src/fmt.rs`) cuts worktree names so that some look alike or read like a riddle. Found in the review of
`2026-12-27-status-names-the-project.md`. Pairs that look alike:

- `add-payment-page/cart` and `fix-payment-page/cart` in 80 columns.
- `api-service/login` and `web-service/login` in 80 columns with the mark `(nobody waits)`.
- `ann/api/login` and `ann/web/login`, when `bob/api/login` and `bob/web/login` are in the table too, in 80 columns with the mark.

Where very few columns are left, the cell reads `…i`, which says nothing.

## Acceptance criteria

- [ ] The first folder is cut in the middle (`add…page/…`), so that the pairs above differ.
- [ ] All folders before a shared last name are kept if they fit (`ann/api/…`).
- [ ] Where fewer than 4 columns are left, only `…` is shown.
- [ ] `docs/features/status.md` and the decision `docs/decisions/2026-12-27-how-status-names-the-project.md` say so, with named tests.

## Log

- 2026-12-28: filed by the merger, from the review.
