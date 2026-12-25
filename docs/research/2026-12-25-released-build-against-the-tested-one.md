# The build we plan to release is not the one we test, and on Linux it does not know every user

Date 2026-12-25. Track: CLI release practice. The question: do the four builds planned in the
[release path](2026-12-24-release-path.md) behave as the build that CI tests, now that milestone 2 has changed
what qrun asks of the system?

## Answer

| | What we found | Goes to |
|---|---|---|
| 1 | The static Linux build (musl) asks only `/etc/passwd` for the user's home folder, not LDAP, SSSD or the like. For such users `HOME` names the queue again, so two commands with different `HOME`s have two daemons, and their jobs can overlap. By reading, not by a run | `2026-12-25-static-build-does-not-know-every-user.md` |
| 2 | All four builds can run natively on GitHub's free runners, also ARM Linux and Intel Mac. No emulation is needed, so the whole suite can run on what is released | `2026-12-24-release-binaries.md` |
| 3 | `dist`'s install script leaves out the checksum, with one line and no error, where there is no `sha256sum` | same |
| 4 | An install script that goes by `uname -m` gives an Apple Silicon Mac the Intel build if it is started under Rosetta. The jobs of such a daemon would then run translated too | same |
| 5 | The harm of `cp` over the running binary does not go away when the daemon ends. A fresh copy moved into place cures it, and no result is lost | same |

## 1. The user database in a static build

Since milestone 2 the queue lies in the home folder that `getpwuid_r` gives, whatever `HOME` says
([decision](../decisions/2026-12-24-the-user-names-the-queue.md)). `HOME` counts only if there is no entry
(`choose_home` in `src/config.rs`).

- With glibc, `getpwuid_r` asks every source that `/etc/nsswitch.conf` names. musl does not load those modules:
  it reads `/etc/passwd`, and otherwise knows only the protocol of `nscd`
  ([its author and a glibc maintainer, 2020](https://openwall.com/lists/musl/2020/10/23/10)).
- The `libc.a` that Rust 1.99.1 links into a musl build is musl 1.2.5. `strings` finds `/etc/passwd` and
  `/var/run/nscd/socket` in it, and no `nsswitch`.
- So a user from a directory service has no entry, unless `nscd` runs. Where `HOME` is their usual one, nothing
  changes: same folder. With another `HOME` (a test script, an agent with a home of its own) they get a second
  queue without a word. That is the fault that the decision above removed.
- The same machine can also have both builds: `cargo install` makes a glibc one there. The two agree unless `HOME`
  differs.

CI cannot see this: it builds for glibc, and its user is in `/etc/passwd`.

Not tried on Linux. A way out that needs no other build: if there is no entry, ask `getent passwd UID`, the
system's own command, which goes through glibc.

Nothing else in the sources stands in the way of musl. `cargo check --all-targets --target
aarch64-unknown-linux-musl` passes, with a stand-in for the C compiler. This shows that the types fit, not that it links or runs.

## 2. Where to build and run each one

Read on 2026-12-25 in the workflow files themselves:

| | Runs what it built? |
|---|---|
| [ripgrep](https://github.com/BurntSushi/ripgrep/blob/master/.github/workflows/release.yml) | yes: `--version` and the completions; for ARM Linux under `qemu` in a `cross` container, for the Intel Mac on an ARM runner |
| [just](https://github.com/casey/just/blob/master/.github/workflows/release.yaml) | not in the workflow; the man page comes from a debug build (its script `bin/package` was not read) |
| [hyperfine](https://github.com/sharkdp/hyperfine/blob/master/.github/workflows/CICD.yml) | yes: `cargo test` for every target, also musl, through `cross`; for ARM only the tests of the program itself |

All three build both Mac binaries on an ARM runner. `qrun` needs more than `--version`, as it starts a daemon.
Runners that execute each build natively, [free for public repositories](https://docs.github.com/en/actions/reference/runners/github-hosted-runners)
(labels from the [list of images](https://github.com/actions/runner-images)):

| Target | Runner |
|---|---|
| `x86_64-unknown-linux-musl` | `ubuntu-24.04` |
| `aarch64-unknown-linux-musl` | `ubuntu-24.04-arm` |
| `aarch64-apple-darwin` | `macos-latest` |
| `x86_64-apple-darwin` | `macos-15-intel` or `macos-26-intel` |

`ring` needs a C compiler for musl. Debian's `musl-tools` has `musl-gcc` on ARM too, and nothing named
`aarch64-linux-musl-gcc` ([file list](https://packages.debian.org/trixie/arm64/musl-tools/filelist)). The crate `cc`
1.15.0 looks for `musl-gcc` by itself only for `x86_64`; for `aarch64` it wants `aarch64-linux-musl-gcc`. So ARM probably
needs `CC_aarch64_unknown_linux_musl=musl-gcc`. Concluded from the source of `cc`, not tried.

## 3. Install scripts

- [`dist`](https://github.com/axodotdev/cargo-dist/blob/main/cargo-dist/templates/installer/installer.sh.j2) (0.34.0 is still
  the newest): `verify_checksum` prints that it skips the check and returns 0 if `sha256sum` is missing. The earlier finding
  said without this limit that it checks. macOS 27.2.1 has `/sbin/sha256sum`; older ones were not looked at. The rest is sound: it copies
  into a temporary folder inside the target folder, and then uses `mv`.
- `dist` asks `sysctl hw.optional.arm64` on a Mac.
  [`just`'s script](https://github.com/casey/just/blob/master/www/install.sh) goes by `uname -m`.
- Tried here: `arch -x86_64 /bin/sh -c 'uname -m'` prints `x86_64` on Apple Silicon, and a `/bin/zsh` started from there
  says the same: children stay translated. With the ARM build of qrun called from such a shell, the job's `uname -m` and
  that of its child print `arm64`, because the daemon is started by launchd. An Intel build was not tried. It
  matters for a benchmark queue: translated jobs measure something else.

## 4. `cp` over the running binary, again

Repeated with the build of today's `main`, a `QRUN_HOME` of its own and a second build with another signature:

| Step | Result |
|---|---|
| `cp new bin/qrun` while the daemon runs a job | `--version`: exit 137, nothing printed |
| 6 seconds later, the job over | still 137 |
| The daemon ended with `kill` | `--version`, `wait` and `status`: still 137 |
| `cp bin/qrun bin/fresh && mv bin/fresh bin/qrun` | `--version`: exit 0; `wait 0` gives the job's own exit 7 |
| `mv` of the new build during a job | `wait 1` gives exit 7, same daemon |

So neither waiting for the daemon to end when idle nor stopping it helps. The README can give one command that does.

## What else has changed since the first finding

- The crate would now hold 233 files, not 173. No file in `src/` includes one from outside, as before.
- An upgrade takes effect by itself: a daemon ends once it has been idle for 10 minutes
  ([daemon](../features/daemon.md), "After an upgrade"). The first finding did not have this yet.

## Still uncertain

- A musl build that links and runs, and the suite on it.
- Whether macOS stops a binary downloaded with a browser (from the first finding).
