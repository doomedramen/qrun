---
title: Give advice in the installer that makes qrun found in a new terminal
status: in-progress
milestone: 3. Released
priority: P2
area: release
created: 2026-12-29
raised-by: agent
owner: loop-implementer
branch: 2026-12-29-the-installers-advice-does-not-make-the-command-found
rejections: 0
---

## Problem

At its end `scripts/install.sh` names a file for the `PATH` line. The README sends people to that line. It is wrong in these cases:

- **Linux with bash**: it says `~/.profile`, "then restart terminals and agents". A new terminal window starts bash as a shell that is no login shell and reads `~/.bashrc` only, so `qrun` is still `command not found`, also for agents started from there.
  Ubuntu 24.04 and Debian, 1 of 1 each: `bash -ic` does not find it, `bash -lc` does. (That a desktop terminal starts such a shell is general knowledge, not tried on a desktop.)
- **macOS, if another `qrun` is in `/usr/local/bin` or `/opt/homebrew/bin`**: it says `~/.zshenv`, but `/etc/zprofile` puts those folders in front again in a login shell, which Terminal opens. `zsh -c` finds the new one, `zsh -lc` the old one.

Small ones in the same script, seen with stand-ins: on Windows shells (`MINGW*`, `MSYS*`, `CYGWIN*`) it recommends `cargo install`, though Windows is not supported; `QRUN_INSTALL_DIR=/` gives a message that ends in a colon; a folder with `$` or `"` in its name
gives an `export` line that does not work.

## Acceptance criteria

- [ ] After following the text on Linux with bash, the stock files of Ubuntu and Debian and a `PATH` without the folder, `bash -ic 'command -v qrun'` and `bash -lc 'command -v qrun'` both find it, tried in a container. Or the text says that a new login is
      needed, and gives the line for the shell of now.
- [ ] After following it on macOS with another `qrun` in one of those folders, `zsh -c` and `zsh -lc` find the new one.
- [ ] The three small ones are mended. `tests/install.rs` has the new texts.
- [ ] The README sentence about that line and `docs/architecture.md` (the installer, "At the end") agree, and so does the comment above the `case` in the script.
- [ ] `.github/workflows/ci.yml` names `actions/checkout` by its commit, as `release.yml` does with every action.

## Notes

- `case ${SHELL:-}` at the end of `scripts/install.sh`. No file under `src/` is touched.

## Log

- 2026-12-29: filed from the bug hunt before the first release (`docs/research/2026-12-29-bug-hunt-before-the-first-release.md`).
