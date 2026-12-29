---
title: Choose how somebody can report a security hole in private
status: needs-input
milestone: 3. Released
priority: P3
area: release
created: 2026-12-29
raised-by: agent
owner: unassigned
branch:
rejections: 0
---

## Problem

The README sends every report to public issues. There is no `SECURITY.md`, and GitHub shows no security policy. qrun by design runs commands outside the sandboxes of agents, so whoever reviews it looks for that first, and whoever finds a hole can only publish it.
The release does not wait for this.

## Question

Which way do you want? Only you can turn on the first, and the second publishes an address of yours.

1. **GitHub's private reporting (recommended).** You turn it on: repository Settings, "Advanced Security", "Private vulnerability reporting". An agent then writes a `SECURITY.md` of a few lines that points to it, and says what counts as a hole: that `qrun run` runs any command with
   the user's rights is on purpose.
2. A `SECURITY.md` with an e-mail address that you name.
3. Nothing for now: reports stay public.

## Answer

## Log

- 2026-12-29: filed from the bug hunt before the first release (`docs/research/2026-12-29-bug-hunt-before-the-first-release.md`).
