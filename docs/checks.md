# Checks

Which check runs when, and why there (L17). The aim is that a mistake is caught by the
cheapest check that can catch it, and that nobody waits for a check that tells them
nothing new. A tune-up keeps this page true; the commands themselves live in the
project's one place for commands, named below.

- **Commands live in**: `.loop/config.toml`
- **Hooks are set up by**: none

## When each check runs

| Stage | Meant for | Time to aim for | Checks |
|---|---|---|---|
| While working | The tests of the part being changed | seconds | `cargo test <part of the test name>`; `cargo test --test docs` after a change to the docs or tickets |
| On commit | Formatting, quick lint, a scan for secrets | under 5 seconds | None |
| Before a merge | The commands under `[commands]` in `.loop/config.toml`, all but `run` | minutes | `cargo build`; `cargo test`, on macOS and on Linux; `cargo clippy --all-targets -- -D warnings`; `cargo fmt --check`. For a branch that changes only docs, tickets and files of the loop: `cargo test --test docs`, with `cargo test --test unload` if anything in `docs/` is among them, and `cargo test --test integration` if `docs/using.md` is. Several approved branches can share one run of these checks. Which files count, and what the reviewer need not repeat, is in `.loop/local.md`. After the merge, the trial and install steps there, and a look at the last finished CI run of `main`. |
| CI | Other systems and versions, slow end-to-end tests | holds nobody up | On every push and pull request that `ci.yml` names: build, test and lint on macOS and on Linux, with and without a systemd user manager; the oldest supported Rust; the files of the crate and a build from them; the licences of the dependencies. A push to `main` ends the unfinished run of the push before it. A job that got no machine is no failed check, and is started again by itself ([a red run](architecture.md#a-red-run)). Known security holes (`cargo-deny check advisories`) only when `ci.yml` is started by hand, and for a release. On a version tag `release.yml` checks, builds the binaries, tries the installer, and makes a draft release. By hand before a release and after it: `try-release.yml` installs it on fresh machines ([trying a release](architecture.md#trying-a-release)). |
| Scheduled | Long random trials, dependency audits, benchmarks | as long as needed | None |

**Before a release every check on this page has passed**, whatever its stage. Each
milestone's review pack shows the newest result of each.

## Moved or dropped

One line per check that changed its stage or was removed: the date, from where to where, the reason,
and the decision record if the human was asked.

- 2026-12-31: for a branch that changes only docs, tickets and files of the loop, all but the docs test left the stage "Before a merge" (`tests/unload.rs`, which reads all of `docs/`, stays for a change there, and the integration tests for `docs/using.md`). The CI still runs everything on the push. 24 such suites waited 4.7 hours in the queue, and all
  passed ([decision](decisions/2026-12-31-the-loop-has-queue-groups-of-its-own-and-lands-in-stacks.md), by the human).
- 2026-12-31: asked and left as it was: the checks on GitHub's Macs, while there are too few of them ([decision](decisions/2026-12-31-the-checks-stay-while-github-has-too-few-macs.md), by the human).
