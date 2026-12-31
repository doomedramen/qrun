---
title: Name the right .zprofile in the installer if ZDOTDIR is set
status: done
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

- [x] With `ZDOTDIR` exported, the installer names the `.zprofile` that zsh reads. `tests/install.rs` shows it.
- [x] `docs/architecture.md` ("The install script", "At the end") agrees.

## Notes

- `~/.zshenv` stays right if `ZDOTDIR` is set in that file. If it is set before zsh starts, zsh reads `$ZDOTDIR/.zshenv` too.

## Log

- 2026-12-29: filed while working on `2026-12-29-the-installers-advice-does-not-make-the-command-found.md`.
- 2026-12-30, implementer: with `ZDOTDIR` exported, the installer names `.zprofile` in that folder, and `.zshenv` there too unless `~/.zshenv` has the word `ZDOTDIR`. Tried first with a `HOME` of its own on macOS: with
  `ZDOTDIR` from `~/.zshenv`, `zsh -lc` reads `~/.zshenv` and `$ZDOTDIR/.zprofile`; with it set before, `$ZDOTDIR/.zshenv` and `$ZDOTDIR/.zprofile`; `zsh -c` the same without `.zprofile`.
  Tests in `tests/install.rs`: `it_names_the_files_that_zsh_reads_with_zdotdir`, and `zsh_looks_there_first_after_the_advice_with_zdotdir`, which follows the advice and starts `zsh -c`, `-lc` and `-ic` with a
  `HOME` of its own. With the old installer both fail, the second with `/usr/local/bin` first in `zsh -lc`. Without `ZDOTDIR` the text is as before. One that is set and not exported cannot be seen; `docs/architecture.md` says so.
  The checks are in the log of `2026-12-29-a-script-larger-than-the-pipe-still-ends-ok.md`.
- 2026-12-31: closed by the merger. A full pipe on standard input stays accepted, with the reason in a decision; only folders with a name of a daemon are taken over in `jobs/`; the installer names the files zsh reads with `ZDOTDIR`. Stack checked at 1e0c3b9: macOS 539 and Linux 547 passed, 0 failed. Review: approved.
