# How small Rust tools release, and what stands between qrun and the same

Date 2026-12-24. Track: CLI release practice. The question: what is the simplest sound way to release
qrun, and does an install or an upgrade by each usual way work with a daemon that keeps running?
Builds on the "Release" part of the [spec research](2026-12-24-spec-research.md).

## Answer

| | What we found | Goes to |
|---|---|---|
| 1 | An upgrade that writes over the old file (`cp new ~/bin/qrun`) breaks qrun on macOS while the daemon runs: every command is killed, without a message, exit 137. Moving the new file into place is safe, and so are `install`, `cargo install` and Homebrew's way | `2026-12-24-release-binaries.md` |
| 2 | The crate would hold 173 files, among them 55 of `tickets/` and 52 of `docs/`. A published version can never be deleted. 18 files are enough | `2026-12-24-crate-holds-only-the-crate.md` |
| 3 | Four builds cover macOS and Linux. On Linux the static ones (musl) run whatever the version of the system's C library | `2026-12-24-release-binaries.md` |
| 4 | The first publish on crates.io has to be done by hand by the owner of the account; later ones need no stored secret | both tickets |
| 5 | `brew install OWNER/tap/qrun` is still one command, although Homebrew now asks for trust in other people's taps | `2026-12-24-release-binaries.md` |

## How this was found

Workflows, install scripts and docs were read on 2026-12-24 (links below), through a tool that
summarises them: names and numbers are theirs, but this is not a line-by-line reading. No release
was made, and `dist` was not run. The trials ran on macOS 27.2.1 (arm64) with the release build of
`main`, each with a `QRUN_HOME` of its own.

## 1. Replacing the binary while the daemon runs

qrun differs from ripgrep or just in one way that matters here: its binary is nearly always running,
as the daemon. "The new version" was the same build signed again under another name, so that its
signature differs, as that of a real new version does. Each time the daemon was running a job of 5
seconds when the file was replaced:

| How | `qrun --version` | `qrun wait ID` | The daemon and its job |
|---|---|---|---|
| `cp new bin/qrun` (2 of 2 tries) | exit 137, prints nothing | exit 137, prints nothing | go on, job succeeds |
| `mv new bin/qrun` | exit 0 | the job's output, exit 0 | go on |
| `install -m 755 new bin/qrun` | exit 0 | the job's output, exit 0 | go on |
| Homebrew's layout: a link moved to a new folder, the old folder deleted | not tried | not tried; a new `run`: exit 0 | goes on (no job was running) |

After `cp`, a `status` about 12 seconds later was still killed. The crash report says
`SIGKILL (Code Signature Invalid)`, `Taskgated Invalid Signature`. The likely reason, not confirmed
in Apple's docs: macOS remembers the signature of a file that is in use, and `cp` changes the content
of that same file. Putting a fresh copy in place with `mv` cured it at once, and `wait` then gave the
job's result. With the daemon stopped before the `cp`, the one try went well.

It matters because exit 137 is also what qrun says for a killed job
([daemon](../features/daemon.md)): an agent takes "qrun cannot run" for "my job was killed". qrun
cannot say anything itself, as it never gets to run.

- `just`'s [install script](https://github.com/casey/just/blob/master/www/install.sh) uses `cp`, so
  copying that script would bring the fault along. It also checks no checksum.
- The [script that `dist` generates](https://github.com/axodotdev/cargo-dist/blob/main/cargo-dist/templates/installer/installer.sh.j2)
  uses `mv` and checks the checksum. By default it adds a line to the user's shell startup files
  (`.profile`, `.zshrc` and others) if the folder is not on `PATH`.
- `cargo install --force` gives a new file: with a small crate, the file number (inode) changed
  and the old program ran on.

Also right after the daemon was stopped, all of these ways start the new one from the definition that
launchd still holds. The definition names the path that was called, so with Homebrew the link
(`.../bin/qrun`) and not the versioned folder: an upgrade does not leave it pointing at nothing.

Not tried: Linux, where a system normally refuses to write over a running program ("Text file busy").

## 2. The crate

`cargo package --list` on `main`: 173 files, 245 KB compressed. It takes everything git knows:
`tickets/`, `docs/`, `milestones/`, `.loop/`, `.claude/`. The limit is 10 MB, so nothing stops it. But
"a publish is generally permanent" ([Cargo book](https://doc.rust-lang.org/cargo/reference/publishing.html)).

With `include = ["/src/**", "/README.md", "/LICENSE"]` in a copy of the crate: 18 files, 59 KB. No
source file reads a file outside `src/`. Packaged with `--no-verify`: a build from the package was
not tried. `Cargo.toml` also has no `repository`; cargo warns about it.

The name `qrun` was still free on crates.io and in Homebrew's core on 2026-12-24 (both answer 404).

## 3. What others build

| | Linux | macOS | Checksums | Proof of origin | Release |
|---|---|---|---|---|---|
| [ripgrep](https://github.com/BurntSushi/ripgrep/blob/master/.github/workflows/release.yml) | musl and gnu, through `cross` | both, on `macos-latest` | one file each | attestation | a draft; a person publishes it |
| [just](https://github.com/casey/just/blob/master/.github/workflows/release.yaml) | musl only | both, on `macos-latest` | `SHA256SUMS` | none | at once |
| [hyperfine](https://github.com/sharkdp/hyperfine/blob/master/.github/workflows/CICD.yml) | musl and gnu, through `cross` | both, on `macos-15` | none | none | at once |
| [pueue](https://github.com/Nukesor/pueue/blob/main/.github/workflows/package-binary.yml) | musl only | both, on `macos-latest` | not looked at | not looked at | not looked at |

- All four write their workflow by hand, and none of the first three publishes to crates.io or
  Homebrew from it.
- qrun needs four builds: `aarch64` and `x86_64`, each for `apple-darwin` and `unknown-linux-musl`.
- pueue ships musl builds, so its daemon can be built that way. The one part of qrun in C is `ring`
  (through `rustls` and `rcgen`). Building for `aarch64-unknown-linux-musl` on a Mac with Apple's
  `clang` fails there (`stddef.h` not found), so build the Linux binaries on Linux.
- pueue's workflow does not run what it built. qrun should: the tests in CI use a gnu build, and the
  released one is another.

[`dist`](https://github.com/axodotdev/cargo-dist/releases) (cargo-dist) is maintained: 0.34.0 came out
on 2026-11-01. It writes the workflow, the install script with checksums, attestations and the
formula for a tap. For the tap it wants a personal access token with the `repo` scope as a secret
([docs](https://axodotdev.github.io/cargo-dist/book/installers/homebrew.html)), which can write to
more than the tap.

## 4. crates.io

[Trusted publishing](https://rust-lang.github.io/rfcs/3691-trusted-publishing-cratesio.html) lets a
GitHub workflow publish without a stored token. It can be set up only once the crate exists, so
version one is published by hand ([Rust blog](https://blog.rust-lang.org/2025/07/11/crates-io-development-update-2025-07)).

## 5. Homebrew

Since [6.0.0](https://brew.sh/2026/06/11/homebrew-6.0.0/) a tap that is not Homebrew's own needs the
user's trust. Installing by the full name (`brew install OWNER/tap/qrun`) counts as trust in that one
formula. The short name fails until `brew trust` is run ([docs](https://docs.brew.sh/Tap-Trust)). So
the README must give the full name.

## What it means for qrun

The order we recommend: the crate in shape, then the human publishes the first version by hand, then
`dist` for the four builds, the install script and the tap, with the release kept as a draft until the
built binaries have been run. If `dist` turns out to be in the way, a hand-written workflow in the
manner of `just`'s is the other choice, with `mv` in the install script.

## Still uncertain

- Whether macOS stops a binary that was downloaded with a browser. qrun's is signed only by the
  linker ("adhoc"). Not tried, because it can put a dialog on the user's screen.
- A musl build of qrun itself, and whether `dist`'s script picks it on a system with glibc.
