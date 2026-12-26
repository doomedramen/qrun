---
title: Install a released binary with one command, safely while the daemon runs
status: open
milestone: 3. Released
priority: P1
area: release
created: 2026-12-26
raised-by: agent
owner: unassigned
branch:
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

- [ ] `install.sh`, a POSIX `sh` script, installs the binary for this system on macOS and Linux, `aarch64` and `x86_64`, with `curl` or, if that is
      missing, `wget`. The release workflow adds it to the draft.
- [ ] It installs the version of the release that it is a file of, not one that came out in between.
- [ ] It checks the checksum, with `sha256sum` or `shasum`, whichever there is. If it does not match or cannot be checked, it installs nothing, says why and
      exits with an error. The same for another system or processor, where it points to `cargo install --locked qrun`.
- [ ] It moves the new file into place from the same folder (`mv`), and leaves nothing else behind, also when it is stopped half-way.
- [ ] A download that is cut off runs nothing: everything is in a function that is called in the last line.
- [ ] On Apple Silicon it installs the `aarch64` build, also when it is started under Rosetta (`arch -x86_64 /bin/sh`).
- [ ] It ends with one or two lines: the version and the path, and the next step. It says so when the folder is not on `PATH` or another `qrun` is found first there.
- [ ] It can take the files from another address, or a folder, so that it can be tried before anything is public.
- [ ] Shown on macOS: the same command run again while the daemon runs a job. The job ends with its own code, and `qrun wait ID` from the new binary
      returns it.
- [ ] CI runs it on macOS and in a Linux container with files of the same run, in the good case, with a wrong checksum and without a checksum program.
- [ ] The README tells people who put a binary in place by hand to use `mv` or `install`, not `cp`, and
      what exit 137 without any output means. It gives the cure:
      `cp qrun fresh && mv fresh qrun` in that folder. Stopping the daemon does not help.

## Notes

- `docs/research/2026-12-24-release-path.md`, part 1; `docs/research/2026-12-25-released-build-against-the-tested-one.md`, parts 3 and 4: what the
  scripts of `just` and `dist` get right and wrong.
- `sysctl -n hw.optional.arm64` tells Apple Silicon also under Rosetta.
- Whether macOS stops a binary that was downloaded with a browser is not known. A trial must not open a dialog on the human's
  screen. If it stays unknown, the README recommends the script and says nothing about it.

## Log

- 2026-12-26: split off from `2026-12-24-release-binaries.md`, which was too much for one sitting. Its criteria on installing are here.
