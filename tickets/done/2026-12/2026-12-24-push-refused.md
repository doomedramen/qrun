---
title: Push to origin main was refused
status: done
milestone: 1. Agreed behaviour
priority: P1
area: cli
created: 2026-12-24
raised-by: agent
owner: loop-orchestrator
branch:
rejections: 0
---

## Problem

The merger's `git push origin main` was refused, so merged work is only local.

## Question

The push failed with:

```
To https://github.com/doomedramen/qrun.git
 ! [rejected]        main -> main (non-fast-forward)
error: failed to push some refs to 'https://github.com/doomedramen/qrun.git'
hint: Updates were rejected because the tip of your current branch is behind
hint: its remote counterpart. If you want to integrate the remote changes,
hint: use 'git pull' before pushing again.
hint: See the 'Note about fast-forwards' in 'git push --help' for details.
```

`origin/main` has two commits that local `main` lacks: `3f0fd67 Rename agentq to qrun`
and `2093090 Revert "Rename agentq to qrun"`. Together they change no files (checked
with `git diff --stat $(git merge-base main origin/main) origin/main`, empty). Options:
merge `origin/main` into `main` and push (keeps both commits; the option the agent
would choose), rebase local `main` onto it (rewrites local hashes that tickets may
cite), or force push (drops the two commits). Which?

## Answer

The human, 2026-12-24: "Merge and push" (the first option).

## Log

- 2026-12-24: filed by the merger.
- 2026-12-24: merged `origin/main` in 0fac733, which changes no file. Closed; pushed with
  this commit.
