---
title: Give advice in the installer that makes qrun found in a new terminal
status: done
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

- [x] After following the text on Linux with bash, the stock files of Ubuntu and Debian and a `PATH` without the folder, `bash -ic 'command -v qrun'` and `bash -lc 'command -v qrun'` both find it, tried in a container. Or the text says that a new login is
      needed, and gives the line for the shell of now.
- [x] After following it on macOS with another `qrun` in one of those folders, `zsh -c` and `zsh -lc` find the new one.
- [x] The three small ones are mended. `tests/install.rs` has the new texts.
- [x] The README sentence about that line and `docs/architecture.md` (the installer, "At the end") agree, and so does the comment above the `case` in the script.
- [x] `.github/workflows/ci.yml` names `actions/checkout` by its commit, as `release.yml` does with every action.

## Notes

- `case ${SHELL:-}` at the end of `scripts/install.sh`. No file under `src/` is touched.

## Log

- 2026-12-29: filed from the bug hunt before the first release (`docs/research/2026-12-29-bug-hunt-before-the-first-release.md`).
- 2026-12-29: done. The script changes no file but the program, as before.
  - **Advice**: zsh `~/.zshenv` and `~/.zprofile`, bash `~/.bashrc` and the login file that is there (`.bash_profile`, `.bash_login`, else `.profile`), fish `config.fish`, any other
    shell `.profile`. Without `SHELL`, as in many containers, it is that for bash. For zsh both files are named always, not only beside another `qrun`: Alpine's `/etc/zsh/zprofile` sets `PATH` anew, so
    `zsh -lc` lost the folder there with `.zshenv` alone (tried in a container; the new advice was not tried on Alpine).
  - **Linux**: containers of `ubuntu:24.04` and `debian:stable-slim`, a new user with the stock files for each case, the last line of the installer put into the files it names, shells started with `env -i` and a
    `PATH` without the folder. bash, zsh and fish, each also with another `qrun` in `/usr/local/bin` and with a folder named `a $HOME "b"`; bash also with `.bash_login` and with a `.bash_profile`. `-lc`, `-ic` and
    `-lic` found the new one in all cases, `-c` too in zsh and fish. `bash -c` reads no file: it finds it if a new terminal started it (`bash -ic "bash -c ..."`, all cases), not with the old `PATH`.
  - **macOS**: with a `HOME` of its own. No other `qrun` was put into the real `/opt/homebrew/bin`; a stand-in named `gsed` beside the new `qrun` shows the order, because that folder has a `gsed`. With the old advice
    `zsh -lc` and `zsh -lic` found the one of Homebrew, with the new one `zsh` and `bash` with `-c`, `-lc`, `-ic` and `-lic` all found the new one.
  - **Small ones**: Windows shells get "Windows is not supported", `QRUN_INSTALL_DIR=/` a reason of its own, and `\`, `"`, `$` and a backquote are escaped in the line (in fish a backquote in the folder name still goes wrong).
  - `ci.yml` names `actions/checkout` by the commit that `release.yml` has; `actionlint` 1.7.12 has one remark, SC2086 on `rustup target add $linux`, a line that was there before and means it.
  - **Checks**: `cargo test --test install --test docs`: 7 and 5 passed (macOS). With the old script 4 of the 7 fail, among them the new `the_shells_find_it_after_the_advice`.
    `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check`: exit 0. No full suite, as the brief said: the merger runs it on both systems.
  - Raised: `2026-12-29-the-installer-does-not-know-zdotdir.md`.
- 2026-12-29: review: approve with changes. Both are made, and they replace what the entry above says about odd names and about the wording.
  - **A, odd folder names.** The reviewer found that on macOS `zsh -lc` ran a backquoted command in the name of the folder (`.zshenv` puts it on `PATH`, `/etc/zprofile` evaluates that), that a `:` gives a line that never works, and
    that `\c` cut the line "is installed". A folder with a backquote, `$`, `"`, `\`, `:` or a line break in its name is now refused with one line before anything is downloaded, also if it comes from `HOME`. The
    escaping is gone. A space and an apostrophe still work: `the_shells_find_it_after_the_advice` has both, `after_a_failure_all_is_as_before` the refused ones.
  - **B, wording.** "at the end of both ~/.zshenv and ~/.zprofile (make them if they are not there)", the same for bash and beside another `qrun`; for one file "(make it if it is not there)". README and architecture agree.
  - **Checks** (macOS): `cargo test --test install --test docs`: 7 and 5 passed; `dash -n scripts/install.sh`, `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check`: exit 0. With the script from before the review, 4
    of the 7 fail: `after_a_failure_all_is_as_before` and `it_ends_with_the_next_step` cover the changes, the other two fail only because that script needs `sed`, which the tests no longer give it. The containers were not run again: the files and the line for `PATH` are the same. No full suite, as the brief said.
- 2026-12-29: the merge stopped at `the_shells_find_it_after_the_advice` on Linux (job 1387). The advice was right: with `bash -ic` Ubuntu's `/etc/bash.bashrc` prints a hint about sudo on stdout, and the test compared all of stdout.
  - The test now compares only what stands between two marks that its own command prints, for every shell.
  - `scripts/install.sh` cannot trip over this: it starts no shell that reads start files. It reads the output of `uname`, `sysctl`, `mktemp`, the checksum program and the new `qrun --version`, and `command -v qrun` runs in the script's own `sh`.
  - **Linux** (Ubuntu machine `qrun-linux`, bash and zsh, no fish): `tests/install.rs` built alone with `rustc --test`, because it needs no crate and the disk is nearly full: 7 passed. With the advice changed to leave out `.bashrc` the test
    fails at `bash -ic`, and its message shows the hint in stdout, so the case of the merge was there.
  - **macOS** (bash and zsh, no fish): `cargo test --test install`: 7 passed. With the login file of bash left out it fails at `bash -lc`, with `.zshenv` left out at `zsh -c`.
  - `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check`: exit 0. No full suite, as the brief said.
- 2026-12-29, closed by the merger: the installer's advice names every file that makes qrun found. Review: approved with changes, made. On top of the stack of seven branches: `cargo build`, `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check` exit 0; `gtimeout 600 cargo test --no-fail-fast` on macOS 465 passed, 0 failed (task 1424); `timeout 600 cargo test --no-fail-fast` on Linux 467 passed, 0 failed, clippy exit 0 (task 1423).
