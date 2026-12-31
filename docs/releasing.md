# Releasing

How a version of qrun becomes public. The loop prepares it and tries everything first. Then a person, the owner of the repository and of the crate, takes three steps in one sitting:
push the tag, publish the crate, publish the draft. **No agent takes any of these three, and none touches a token**
([decision](decisions/2026-12-26-how-the-first-release-is-made.md), 6). How it works inside is in [architecture](architecture.md#the-release-workflow).

The commands are for 0.2.0. For another version, put its number in the place of `0.2.0`.

| | Who | What is public afterwards | Way back |
|---|---|---|---|
| [Rehearsal](#the-rehearsal) | the loop | nothing new | - |
| [1. The tag](#1-push-the-tag) | you | the tag | delete it, as long as the crate and the draft are not published |
| [2. The crate](#2-publish-the-crate) | you | version 0.2.0 on crates.io, for good | none. A bad version is yanked and followed by 0.2.1 |
| [3. The draft](#3-publish-the-draft) | you | the binaries, and the install command in the README works | none for whoever has it. Then 0.2.1 |
| [Afterwards](#afterwards) | the loop | nothing new | - |

Between steps 2 and 3 the page on crates.io names an install command that does not work yet. So do 3 right after 2.

## The rehearsal

The loop does this, on the commit that is to be released, before it asks you for anything:

1. `gh workflow run release.yml` and `gh workflow run ci.yml`. A push that changed the release files has started the first one already.
2. `gh run list --limit 5` shows the numbers of the runs, and `scripts/ci look RUN` has to end with exit code 0 for both.
3. `gh workflow run try-release.yml -f release=RUN`, with the number of the run of `Release`. `scripts/ci look` says 0 for this one too. On the Mac, what the step `Start a qrun that a browser
   downloaded` printed has to fit [installing](installing.md#a-download-with-a-browser-on-macos).
4. The tests on macOS and Linux, and every other check in [checks](checks.md), have passed.

If one is red, nothing is lost: the fault is mended on `main`, and the rehearsal begins again with the new commit. The question to you then names the commit.

## Before you start

- About an hour, most of it waiting, **and the tag is pushed before 16:00 UTC**. Later in the day GitHub often has no Mac for the build. `date -u` shows the time.
- An account on crates.io with a confirmed e-mail address ([profile](https://crates.io/settings/profile)).
- `gh auth status` prints `Logged in to github.com`, and `cargo --version` a version.
- `COMMIT`, the commit that was rehearsed. The question that the loop put to you names it.

## 1. Push the tag

In your checkout of qrun:

```sh
git fetch origin
git tag v0.2.0 COMMIT
git show --no-patch --oneline v0.2.0
```

It has to begin with `COMMIT`, or with its first characters if that is the long form. If not: `git tag -d v0.2.0`, and begin again. Then:

```sh
git push origin v0.2.0
```

The last line it prints is ` * [new tag]         v0.2.0 -> v0.2.0`. GitHub now builds the binaries and puts them into a draft that only you can see. That takes about 15 minutes. Find the number of the run,
and look at it when the time is over:

```sh
gh run list --workflow release.yml --branch v0.2.0
scripts/ci look RUN; echo "exit $?"
```

| It ends with | Meaning | What to do |
|---|---|---|
| `exit 0`, and `passed` in each of its 10 lines | the draft is made | go on with step 2 |
| `exit 4` | it goes on | look again in 5 minutes |
| `exit 3`, and `no machine` in a line | GitHub has no Mac at the moment. Nothing is wrong | wait. The jobs are started again by themselves, at most eight tries in all, about two hours. If it still says so then: `gh run rerun RUN --failed`, today or on any of the next 30 days |
| `exit 1`, and `failed` or `stopped` in a line | a fault | stop here, see below |
| `exit 2` | GitHub did not answer | the same command again |

**If the push is refused**, nothing new is public. `git tag -d v0.2.0` takes the tag away on your machine. Begin again.

**If a job failed**, only the tag is public, and nobody can install anything from it. Take it back, and tell the loop which line said `failed`:

```sh
git push origin --delete v0.2.0
git tag -d v0.2.0
```

After the mending, the same number is used again, with a tag on the new commit.

## 2. Publish the crate

This is the step that can never be undone. In a new folder, so that nothing of your checkout gets into the crate:

```sh
git clone --branch v0.2.0 https://github.com/doomedramen/qrun.git qrun-0.2.0
cd qrun-0.2.0
scripts/release check-draft v0.2.0
cargo publish --dry-run --locked
```

- `git clone` prints a long note about a `detached HEAD`. That is as it should be.
- `check-draft` prints `The draft for v0.2.0 is the only one, and has all 9 files.` If it prints anything else, do not go on: see the table in [step 3](#3-publish-the-draft).
- The dry run builds the crate, which takes a minute or two. Its last line is `warning: aborting upload due to dry run`, and the warnings `ignoring test ...` before
  it are as they should be. It needs no token and publishes nothing.

Now make the token, at <https://crates.io/settings/tokens/new>:

- Name: `qrun 0.2.0`. Expiration: the shortest that is offered.
- Scopes: only `publish-new`. (From the second version on: only `publish-update`.)
- Crates: `qrun`.

It is shown once. Copy it, then:

```sh
cargo login
cargo publish --locked
cargo logout
```

- `cargo login` asks for the token. Paste it and press return. It prints that the token is saved.
- `cargo publish` builds the crate again and uploads it. The last line is ``Published qrun v0.2.0 at registry `crates-io` ``.
- `cargo logout` prints that the token has been removed, and reminds you that it still works. So delete it at <https://crates.io/settings/tokens>.

| If | What is public | What to do |
|---|---|---|
| the dry run fails | the tag | stop. Take the tag back as in step 1, and tell the loop the last lines |
| `cargo publish` fails before it says `Uploading`, for any other reason | the tag | the same. Log out and delete the token |
| `cargo publish` says that it found no token, that the token is not allowed to do this, or that the e-mail address is not verified | the tag | nothing is broken. Confirm the address, or make a new token with the scope above. Then `cargo login` and `cargo publish --locked` again |
| the connection breaks, or it `timed out waiting for` the crate | perhaps the version | open <https://crates.io/crates/qrun>. If 0.2.0 is there, go on. If not, wait 5 minutes and run `cargo publish --locked` again. A second upload can do no harm: crates.io refuses a version that it has |
| it is published, and then you find a fault in it | version 0.2.0, for good | do not take step 3. Yank it, so that nobody new gets it: `cargo yank --version 0.2.0 qrun`, with a token that has the scope `yank`. Leave the tag, because the crate names its commit. Tell the loop. The next number is 0.2.1. (In the first 72 hours the owner can also delete the whole crate on its page. Whoever has it keeps it, and the name is then blocked for a day, so a new number is the better way.) |

## 3. Publish the draft

In the same folder:

```sh
scripts/release check-draft v0.2.0
gh release view v0.2.0
gh release edit v0.2.0 --draft=false --latest
```

- `check-draft` looks whether the draft is the only one for the tag, has all nine files, and is not about to be replaced. It changes nothing.
- `gh release view` shows the text that people will read. To change it: `gh release edit v0.2.0 --notes-file FILE`.
- `gh release edit` makes it public and prints its address.

**Only publish when `check-draft` says that all is well.** While a run for the tag is queued or running, it can delete the draft and make a new one, and a release that is published in that second goes with it.

| `check-draft` says | What to do |
|---|---|
| `wait: run RUN for v0.2.0 has not ended` | wait until `scripts/ci look RUN` no longer ends with 4, then try again |
| `there is no draft`, `there is more than one draft`, or that a file is missing or wrong | `gh run rerun RUN` with the number of step 1. It builds again and leaves one whole draft. Wait 15 minutes, then try again |
| `is published already` | it is out. Go on with the check below |

Then check the address in the README. This prints `200`:

```sh
curl -sSLo /dev/null -w '%{http_code}\n' https://github.com/doomedramen/qrun/releases/latest/download/install.sh
```

If it prints `404`, wait a minute. If it stays, look at <https://github.com/doomedramen/qrun/releases>: the release has to be there and marked `Latest`; if it is not, run the `gh release edit` line again.

**If you find a fault now**, everything is public, and whoever has installed it keeps it. Never put another file in the place of one that is out, and never move the tag: the checksums are in the installer. Tell the loop;
0.2.1 is the cure. Until then nobody new should get it: `gh release edit v0.2.0 --prerelease --latest=false` lets the install command give the version before, or, if there is none, an error. And yank the crate as in step 2.

Then answer the question of the loop with "done".

## Afterwards

The loop does this:

1. `gh workflow run try-release.yml -f release=0.2.0` installs the release from its public addresses on fresh machines ([trying a release](architecture.md#trying-a-release)).
2. `Cargo.toml` on `main` gets the next number with `-dev`, such as `0.3.0-dev`, so that a build of `main` does not call itself a released version.

## A later version

The same steps. Before the rehearsal the loop also does this:

- It sets the version in `Cargo.toml`, without `-dev`, and runs `cargo build`, which writes it into `Cargo.lock`.
- It says in `scripts/release-notes.md` what is new for the people who use qrun, and first of all what works differently from before. That is the text of the release.
- It checks the version number: if something changed that [Using qrun](using.md#what-stays-the-same) promises to keep, the second number goes up.
- It takes the newest Rust for the binaries if there is a reason to (`RUSTUP_TOOLCHAIN`, [architecture](architecture.md#the-release-workflow)).
- It tries the new version together with the last released one, on macOS and on Linux:

```sh
d=$(mktemp -d)
curl -LsSf https://github.com/doomedramen/qrun/releases/latest/download/install.sh | QRUN_INSTALL_DIR=$d sh
cargo build --release
scripts/release two-versions "$d/qrun" target/release/qrun; echo "exit $?"
```

It takes about 10 seconds, uses a queue of its own, and ends with `exit 0`. In both directions it tries a newer command with the older daemon, an older command with the newer one, and a daemon of each that takes over the
queue file of the other with jobs in it. Do this for every release, and already before the merge when one of these changes: the pin of pueue, a file in qrun's folders, or a request to the daemon.
What has to stay as it is, is in [Two versions at once](architecture.md#two-versions-at-once). If the new version has a newer pueue, `SPOKEN` in `src/pueue.rs` keeps the older versions that still fit; without
that, commands and daemons of the two do not talk to each other, and the trial fails.

**Without a token.** crates.io can take later versions, not the first one, from the release workflow itself ([trusted publishing](https://crates.io/docs/trusted-publishing)): the owner names the repository and the workflow in the settings of
the crate, and no token is made any more. Then the push of a tag would publish the crate. The [decision](decisions/2026-12-26-how-the-first-release-is-made.md) of today is that a person does it; it is yours to change.
