---
title: Install a released binary with one command, safely while the daemon runs
status: done
milestone: 3. Released
priority: P1
area: release
created: 2026-12-26
raised-by: agent
owner: loop-implementer
branch: 2026-12-26-install-script
rejections: 0
blocked-by: 2026-12-24-release-binaries.md
---

## Problem

The milestone asks for prebuilt binaries that install in one command. `2026-12-24-release-binaries.md` builds them; nothing installs them.

One thing is special to qrun: its binary is nearly always running, as the daemon. On macOS, an install
that writes over that file (`cp`) makes every later `qrun` command die at once with exit 137 and no
message, until the file is replaced properly. An agent reads 137 as "my job was killed". Some usual
install scripts do use `cp`.

To see it: `cp target/release/qrun DIR/qrun`, then with a `QRUN_HOME` of your own
`DIR/qrun submit -- sleep 5`. Make a second version with `cp target/release/qrun new` and
`codesign -f -s - -i other new`. Then `cp new DIR/qrun; DIR/qrun --version; echo $?`. It prints 137.

## Acceptance criteria

Where the script lies, where it installs to and what it leaves alone is decided in
`docs/decisions/2026-12-26-how-the-first-release-is-made.md`, 2 to 4.

- [x] `install.sh`, a POSIX `sh` script, installs the binary for this system on macOS and Linux, `aarch64` and `x86_64`, with `curl` or, if that is
      missing, `wget`. The release workflow adds it to the draft.
- [x] It installs the version of the release that it is a file of, not one that came out in between.
- [x] It checks the checksum, with `sha256sum` or `shasum`, whichever there is. If it does not match or cannot be checked, it installs nothing, says why and
      exits with an error. The same for another system or processor, where it points to `cargo install --locked qrun`.
- [x] It moves the new file into place from the same folder (`mv`), and leaves nothing else behind, also when it is stopped half-way.
- [x] A download that is cut off runs nothing: everything is in a function that is called in the last line.
- [x] On Apple Silicon it installs the `aarch64` build, also when it is started under Rosetta (`arch -x86_64 /bin/sh`).
- [x] It ends with one or two lines: the version and the path, and the next step. It says so when another `qrun` is found first on `PATH`. When the folder is not on
      `PATH`, it prints the line to add and a file that the shell of an agent reads too, which `.zshrc` is not (note below).
- [x] It can take the files from another address, or a folder, so that it can be tried before anything is public.
- [x] Shown on macOS: the same command run again while the daemon runs a job. The job ends with its own code, and `qrun wait ID` from the new binary
      returns it.
- [x] CI runs it on macOS and in a Linux container with files of the same run, in the good case, with a wrong checksum and without a checksum program.
- [x] The README tells people who put a binary in place by hand to use `mv` or `install`, not `cp`, and
      what exit 137 without any output means. It gives the cure:
      `cp qrun fresh && mv fresh qrun` in that folder. Stopping the daemon does not help.

## Notes

- `docs/research/2026-12-24-release-path.md`, part 1; `docs/research/2026-12-25-released-build-against-the-tested-one.md`, parts 3 and 4: what the
  scripts of `just` and `dist` get right and wrong.
- `sysctl -n hw.optional.arm64` tells Apple Silicon also under Rosetta.
- macOS and downloads (`docs/research/2026-12-27-a-strangers-first-install.md`, part 1): a file that `curl` fetched has no quarantine mark, so the script is not affected. A browser marks the
  archive, `tar` passes the mark on to `qrun`, and `spctl --assess` rejects it. What the user then sees was not tried, because it can open a dialog on the
  human's screen; a macOS runner can show it (`2026-12-26-rehearse-the-release.md`). The README sends people on a Mac to the script or to cargo.
- `zsh -c` reads only `.zshenv`, `zsh -lc` also `.zprofile`; `.zshrc` is read only by an interactive shell. A harness that is running keeps its old `PATH`.
- BusyBox (Alpine) knows `sha256sum -c`, not `--check`. Alpine has `wget` and no `curl`; `ubuntu:24.04` and `debian:stable-slim` have neither. All three have
  `sha256sum`, `tar` and `gzip`, none has `shasum`.
- The workflow can write the version and the four checksums into the script. Then there is one file less to fetch.
- `install.sh` has to be added to `draft` in `scripts/release`, which refuses a draft with any file that it does not name, and to `paths` in
  `.github/workflows/release.yml`.

## Log

- 2026-12-26: split off from `2026-12-24-release-binaries.md`, which was too much for one sitting. Its criteria on installing are here.
- 2026-12-27: what the script prints about `PATH` made exact, the note on browser downloads replaced by what was tried, and notes on Alpine added, by the research
  turn on CLI release practice.
- 2026-12-27: implemented. `scripts/install.sh` is the pattern; `scripts/release installer DIR` writes the version and the four checksums into it, and
  `scripts/release try-installer DIR [IMAGE]` installs with it. The release workflow has a job for each of the four systems that does both, and the draft has nine files. Choices are in
  `docs/decisions/2026-12-27-details-of-the-install-script.md`. What was run, with the archives of `scripts/release build` for `aarch64-apple-darwin` (this Mac) and
  `aarch64-unknown-linux-musl` (`qrun-linux`), and stand-ins for the two `x86_64` archives:
  - `scripts/release try-installer DIST` on macOS and with `alpine:3`, `ubuntu:24.04`, `debian:stable-slim`: exit 0 each. That is: install, install again while a job runs, `qrun wait` of the new
    binary returns the job's 7, wrong checksum refused, no checksum program refused. With `cp` in the place of `mv` in `install.sh` it fails on macOS: `qrun wait with 137`.
  - macOS, by hand: `curl -LsSf http://127.0.0.1:8765/install.sh | sh` over a `qrun` of another build (other signature) whose daemon ran a job: new checksum and inode, the job went on, `wait` gave 7.
  - `arch -x86_64 /bin/sh`: `uname -m` said `x86_64`, and `file` says that the installed `qrun` is `arm64`.
  - Alpine, `wget` over http from another container: installed, `qrun run -- echo hello` ran. Debian without `curl` and `wget`: refused, nothing left.
  - Full disk (an image of 10 MB on macOS, a tmpfs of 8 MB in Alpine), a home that cannot be written, SIGINT to the process group while a server was silent, and the real address, which gives 404 until the
    release is published: exit 1 with one reason, nothing left, and the old `qrun` still ran.
  - `install` over a running `qrun` on macOS: works. `cp`: exit 137, and the cure in the README helps.
  - `tests/install.rs` (stand-ins for the binaries): systems, every failure, each cut of the script, the last lines, `curl` and `wget`. `tests/release.rs`: `install.sh` in the draft.
  - `shellcheck` 0.11.0 on `scripts/install.sh`: nothing. `actionlint` 1.7.12 on the workflow: nothing.
- 2026-12-27: not run: anything on GitHub, so neither the new jobs of the workflow nor a real `x86_64` archive. The push of the merge starts the workflow, because it changes files in its `paths`.
- 2026-12-27: checks. `gtimeout 600 cargo test` on macOS: exit 0, 2m00s (task 1016). `timeout 600 cargo test` on Linux (`qrun-linux`): exit 0, 1m40s (task 1021).
  `cargo clippy --all-targets -- -D warnings && cargo fmt --check`: exit 0. GNU `wget` was not tried: neither machine has it, so `downloads_with_curl_or_wget` ran with `curl` only; the
  Ubuntu runners of the CI should have it. BusyBox `wget` was tried by hand, above.
- 2026-12-28: after the review. Reasons to address: (1) a signal while `mv` runs said "not installed" although the new `qrun` was in place; (2) GNU `wget` tries 20 times without a word.
  - (1) Signals are ignored from before `mv` until the temporary folder is gone. A `mv` that fails still says "could not put it into" and leaves nothing. New test
    `a_signal_while_the_program_is_put_in_place_is_too_late` (HUP, INT, PIPE and TERM, before and after the move).
  - (2) `wget -q -t 3 -T 60`. GNU wget 1.25.0 in a container, half a file: exit 4 after 3 tries and 3 s. BusyBox (`alpine:3`) accepts `-t`. The test asks `wget` for half a file too, where there is one.
    `curl` 8.7.1 has a limit already (`--speed-time 60`): a server that says nothing, and one that stops after 3 bytes, were given up after 60 s and 63 s, exit 28.
  - `shellcheck` on `scripts/install.sh`: nothing. `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check` and `cargo test --no-run`: exit 0.
  - `gtimeout 300 cargo test --test install --test release` on macOS: exit 0, 6 and 2 tests (task 1222). The full suites on both systems are left to the merger.
- 2026-12-28: merged and done. Review approved. Installs a released binary with `scripts/install.sh`, written and tried by the release workflow. On the stack of both branches (a75ff01): `gtimeout 600 cargo test` on macOS exit 0 (task 1232); `cargo clippy --all-targets -- -D warnings` and `timeout 600 cargo test` on Linux (`qrun-linux`) exit 0 (task 1231); `cargo build`, clippy, `cargo fmt --check`, `cargo test --no-run` exit 0.
