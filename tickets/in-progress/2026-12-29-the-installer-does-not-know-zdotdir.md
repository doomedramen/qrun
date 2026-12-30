---
title: Name the right .zprofile in the installer if ZDOTDIR is set
status: in-progress
milestone: 3. Released
priority: P3
area: release
created: 2026-12-29
raised-by: agent
owner: loop-implementer
branch: 2026-12-29-a-script-larger-than-the-pipe-still-ends-ok
rejections: 0
---

## Problem

`scripts/install.sh` tells users of zsh to put the `PATH` line into `~/.zshenv` and `~/.zprofile`. Some people set `ZDOTDIR` in `~/.zshenv` to keep the other files of zsh elsewhere. zsh then reads
`$ZDOTDIR/.zprofile` and never `~/.zprofile`. So in a login shell on macOS another `qrun` in `/usr/local/bin` or `/opt/homebrew/bin` still comes first, although the user did what the text says.
Without another `qrun` the line in `~/.zshenv` is enough on macOS.

Tried on macOS with a `HOME` of its own whose `.zshenv` sets `ZDOTDIR`: the folder is first in `zsh -c`, not in `zsh -lc`.

## Acceptance criteria

- [ ] With `ZDOTDIR` exported, the installer names the `.zprofile` that zsh reads. `tests/install.rs` shows it.
- [ ] `docs/architecture.md` ("The install script", "At the end") agrees.

## Notes

- `~/.zshenv` stays right if `ZDOTDIR` is set in that file. If it is set before zsh starts, zsh reads `$ZDOTDIR/.zshenv` too.

## Log

- 2026-12-29: filed while working on `2026-12-29-the-installers-advice-does-not-make-the-command-found.md`.
