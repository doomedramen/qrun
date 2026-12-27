# What can go wrong in a stranger's first install, and what a release cannot take back

Date 2026-12-27. Track: CLI release practice. The question: with the release tickets as they are written, what would still make a
stranger's first install fail or feel unsafe, and which steps of the release cannot be undone? Builds on the
[release path](2026-12-24-release-path.md) and the [released build](2026-12-25-released-build-against-the-tested-one.md).

## Answer

| | What we found | Goes to |
|---|---|---|
| 1 | A browser download of `qrun` for macOS is marked, also after `tar`, and macOS rejects it. What `curl` fetches is not marked, so the script is not affected | `2026-12-26-install-script.md`, `2026-12-26-rehearse-the-release.md` |
| 1 | `curl ... \| sh` ends with exit 0 when the download failed. An agent takes that for installed | `2026-12-26-readme-for-a-newcomer.md` |
| 1 | A `PATH` line in `.zshrc` does not reach a shell started with `zsh -c` | `2026-12-26-install-script.md` |
| 2 | The fault with users from a directory service is real: two daemons, two jobs of one group at the same time | `2026-12-25-static-build-does-not-know-every-user.md` |
| 2 | The static build links with the ordinary `gcc`; `musl-tools` is not needed | `2026-12-24-release-binaries.md` |
| 3 | A second run of the workflow for a tag can leave two drafts, and an upload that fails leaves half of one | same |
| 3 | A new Rust between the rehearsal and the tag can make the tag's run fail, because `scripts/licences` stops at notices that nobody has read | same |
| 4 | A setting of the repository locks a published release and signs what is in it, without a change to the workflow | PROPOSED in [knowledge](../knowledge.md) |

## How this was found

The workflows of ripgrep, just, hyperfine, zoxide, starship and cargo-nextest, four install scripts, and the source of `gh release create`
were fetched on 2026-12-27 and searched or read in part. No script of another project was run. The trials ran on macOS 27.2.1 (arm64), in the
Linux machine (Ubuntu 24.04, arm64) and in throwaway containers, with the static build of `main` (42af1a8). Nothing was published, and
nothing ran on GitHub.

## 1. The first minutes

**macOS and the quarantine mark.** macOS checks a program with the mark `com.apple.quarantine` before it runs it
([Apple's forum](https://developer.apple.com/forums/thread/706442)). Seen here, without starting a marked program:

| File | Mark | `spctl --assess` |
|---|---|---|
| fetched with `/usr/bin/curl`, also inside `sandbox-exec` with a profile that allows everything | none | not asked |
| `qrun` as cargo built it | none | rejected |
| `qrun` unpacked with `/usr/bin/tar` from an archive that has the mark, as a browser sets it | yes | rejected |

`spctl` rejects both because the signature is only that of the linker. Without the mark that has no effect: the same build runs every day. With it,
people report the dialog "Not Opened". We did not provoke it, because it would appear on the human's screen; a macOS runner can.
starship signs and notarizes its Mac builds in its [workflow](https://github.com/starship/starship/blob/master/.github/workflows/release.yml), with a
paid account. That is turned down here for now ([knowledge](../knowledge.md), "Rejected"), so the README sends people on a Mac to the script or to cargo.

**The exit code.** `curl -LsSf BAD-ADDRESS | sh` prints curl's error and ends with exit 0, and so does `sh -c "$(curl ...)"`, tried with an address that does not
exist. The script cannot help, as it never arrives. The address in our decision gives 404 today and will until the draft is published.

**`PATH`.** On macOS `~/.local/bin` is not on `PATH` by itself. Tried with a file of each name in an empty home:

| Shell | Reads |
|---|---|
| `zsh -c` | `.zshenv` |
| `zsh -lc` | `.zshenv`, `.zprofile` |
| `zsh -ic` | `.zshenv`, `.zshrc` |

So a line in `.zshrc`, the usual advice, helps an agent only if its harness was started from such a shell afterwards.

**What is there to install with.** Looked up in the images:

| | `curl` | `wget` | `sha256sum` | `shasum` |
|---|---|---|---|---|
| `alpine:3` (3.25.1) | no | yes (BusyBox) | yes, with `-c` but without `--check` | no |
| `ubuntu:24.04`, `debian:stable-slim` | no | no | yes | no |
| macOS 27.2.1 | yes | not looked at | yes | yes |

**What others do.** The scripts of [just](https://github.com/casey/just/blob/master/www/install.sh) and
[zoxide](https://github.com/ajeetdsouza/zoxide/blob/main/install.sh) put the binary in place with `cp`, which breaks a running qrun on macOS. In zoxide's and
[starship's](https://github.com/starship/starship/blob/master/install/install.sh) a search found no check of a checksum.
[cargo-binstall's](https://github.com/cargo-bins/cargo-binstall/blob/main/install-from-binstall-release.sh) says that some builds of BusyBox `wget` do not check the server's
certificate and print `certificate validation not implemented`; it stops then. Our ticket already asks for more than the first three do.

A checksum that lies beside the archive shows a damaged download, not a release that somebody replaced. Part 4 has an answer to that.

## 2. The static build

It was built in the Linux machine with the ordinary compiler:
`CC_aarch64_unknown_linux_musl=gcc cargo build --release --locked --target aarch64-unknown-linux-musl`, 37 seconds, 9.7 MB. It ran a job on Alpine as root and as an
ordinary user, with the right output and exit code, with no systemd there.

The whole test suite passed on the static debug build, in the same machine: `cargo test --locked --no-fail-fast --target aarch64-unknown-linux-musl`, 363 tests, exit 0, 1 min 19 s
(task 900). That answers what the last finding left open, for ARM.

**Users from a directory service.** In a container of Ubuntu 24.04 with the package `libnss-extrausers`, a user that `getent passwd 5001` finds and `/etc/passwd` does
not have. Two `submit` calls to one group, one with `HOME=/tmp/h1` and one with `HOME=/tmp/h2`:

| Build | User is in | Daemons | The two jobs of 6 seconds |
|---|---|---|---|
| static | directory only | 2, in `/tmp/h1` and `/tmp/h2` | started in the same second |
| static | `/etc/passwd` | 1, in the user's home | one after the other |
| glibc, same source | directory only | 1, in the user's home | one after the other |

So the ticket is right, and its recipe works. `getent` is there in all three images.

## 3. The workflow

- **Two drafts, or half of one.** With `--draft`, [`gh release create`](https://github.com/cli/cli/blob/trunk/pkg/cmd/release/create/create.go) neither looks for an older release of the
  tag nor removes the draft when an upload fails; it does both only without `--draft`. That the server then keeps two drafts for a tag is concluded, not tried. ripgrep makes its
  [draft](https://github.com/BurntSushi/ripgrep/blob/master/.github/workflows/release.yml) first and fills it from each build, so a build that fails leaves a draft with files missing. Ours is made last.
- **A new Rust.** `scripts/licences` stops at a notice that nobody has read, and Rust 1.101 had three new ones. `ci.yml` therefore fixes the version on a push. The release workflow needs
  the same: otherwise the rehearsal can be green and the run for the tag, already public, red.
- **Actions.** GitHub's [advice](https://docs.github.com/en/actions/reference/security/secure-use) is to name an action by its full commit, since a tag can be moved. starship and nextest do so everywhere;
  ripgrep only for the attestation; just, hyperfine and zoxide use tags. Our workflow can do with GitHub's own actions and `gh`.
- **Rights.** ripgrep and zoxide give every job the right to write. starship and nextest give it per job, as our ticket asks.
- The runners named in the last finding are still in [GitHub's list](https://github.com/actions/runner-images).

## 4. What can be taken back

| Step | What is public then | Way back |
|---|---|---|
| The tag is pushed | the tag | it can be deleted and pushed again as long as nothing was released from it |
| The draft is made | nothing | delete it |
| `cargo publish` | the version, its source and its README | `cargo yank`, which deletes nothing. The owner can delete the whole crate in the first 72 hours, later only if it is little used ([policy](https://crates.io/policies)). The name is then blocked for a day ([RFC 4015](https://rust-lang.github.io/rfcs/4015-crates-io-version-deletions.html), in passing). For a fault, a new number is the better way |
| The draft is published | the binaries, and `releases/latest/download/` begins to work | delete it, or mark it as a pre-release; `latest` then gives the version before, and for the first one 404. Who has installed it keeps it |

The order of the last two differs: nextest publishes the crate first, so that a failure there leaves no release behind that cannot be changed; starship publishes the release first. Ours is
the crate first, and we found no reason to change it. In between, the README on crates.io names an install command that gives 404, so the two belong in one sitting.

**Immutable releases.** [A setting of the repository](https://docs.github.com/en/code-security/concepts/supply-chain-security/immutable-releases): once a release is published, its files and its tag cannot be changed, and
GitHub signs a record of the tag, the commit and the files, which `gh release verify` checks. GitHub recommends for it what we plan: a draft with all files, then publish. The price: the tag of a deleted
release can never be used again. nextest uses it. It protects people from a release that is replaced later, by an intruder too, and needs no signing step in the workflow. Only the human can turn it on,
so it is proposed, not planned.

## Still uncertain

- What macOS shows for a marked `qrun`, and whether it does so for a command that an agent starts.
- The `x86_64` builds, and anything on a runner of GitHub.
- Whether a `curl` installed as a snap can write into `~/.local/bin`: starship's script refuses that `curl`.
