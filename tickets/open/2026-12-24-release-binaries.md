---
title: Build release binaries, with an install that is safe while the daemon runs
status: open
milestone: 3. Released
priority: P1
area: release
created: 2026-12-24
raised-by: agent
owner: unassigned
branch:
rejections: 0
blocked-by: 2026-12-24-crate-holds-only-the-crate.md, 2026-12-25-static-build-does-not-know-every-user.md
---

## Problem

The milestone asks for prebuilt binaries that install in one command. Nothing builds them yet.

One thing is special to qrun: its binary is nearly always running, as the daemon. On macOS, an install
that writes over that file (`cp`) makes every later `qrun` command die at once with exit 137 and no
message, until the file is replaced properly. An agent reads 137 as "my job was killed". Some usual
install scripts do use `cp`.

To see it: `cp target/release/qrun DIR/qrun`, then with a `QRUN_HOME` of your own
`DIR/qrun submit -- sleep 5`. Make a second version with `cp target/release/qrun new` and
`codesign -f -s - -i other new`. Then `cp new DIR/qrun; DIR/qrun --version; echo $?`. It prints 137.

## Acceptance criteria

- [ ] A version tag builds `aarch64` and `x86_64` for `apple-darwin` and `unknown-linux-musl`, each with
      a checksum, into a draft release. A person publishes it.
- [ ] Before that, each of the four binaries has run a job on a runner of its own kind, and at least one Linux and
      one macOS binary has passed the overlap demo. The test suite has passed on a musl build.
- [ ] One command installs qrun on macOS and on Linux (a tap, an install script, or both). It checks the
      checksum and moves the new file into place. If it cannot check, it installs nothing and says why.
- [ ] On Apple Silicon it installs the `aarch64` build, also when it is started under Rosetta
      (`arch -x86_64 /bin/sh`).
- [ ] Shown on macOS: the same command run again while the daemon runs a job. The job ends with its own
      code, and `qrun wait ID` from the new binary returns it.
- [ ] The README tells people who put a binary in place by hand to use `mv` or `install`, not `cp`, and
      what exit 137 without any output means. It gives the cure:
      `cp qrun fresh && mv fresh qrun` in that folder. Stopping the daemon does not help.
- [ ] If there is a tap, the README gives the full name (`brew install OWNER/tap/qrun`).
- [ ] The choice between `dist` and a hand-written workflow is recorded in `docs/decisions/`.
- [ ] The steps only the human can do are written down in order: the first publish on crates.io, trusted
      publishing after it, and the tap's repository and token.

## Notes

- Finding, with the trials and what other projects do: `docs/research/2026-12-24-release-path.md`. It
  recommends `dist`.
- `dist`'s script changes shell startup files by default, and its tap needs a token with the wide `repo`
  scope. Weigh both in the decision.
- Second finding: `docs/research/2026-12-25-released-build-against-the-tested-one.md`. It names a free runner for each
  target (`ubuntu-24.04`, `ubuntu-24.04-arm`, `macos-latest`, `macos-15-intel`), so nothing needs `cross` or emulation.
- `dist`'s script skips the checksum, and goes on, where there is no `sha256sum`. It handles Rosetta; `just`'s does not.
- Build the Linux binaries on Linux: `ring` needs a C compiler for the target. `musl-tools` has `musl-gcc`; for `aarch64`
  it probably has to be named: `CC_aarch64_unknown_linux_musl=musl-gcc`.
- The licence texts that go into each archive: `2026-12-24-ship-dependency-licences.md`.
- An agent makes no account, no token and no public release.

## Log

- 2026-12-24: filed by the research turn on CLI release practice.
- 2026-12-25: sharpened by the second research turn on CLI release practice: runners, the suite on musl, the
  checksum, Rosetta, the cure for exit 137.
