# What strangers will build on from 0.2.0 on, and whether it is the way we want it

Date 2026-12-29. Track: CLI release practice. The question: which parts of qrun can we no longer change freely once strangers have installed it, is each of them
right, what do tools of the same kind say about it, and does a queue with waiting jobs survive the way to the next version and back?
Builds on [what the first release fixes for good](2026-12-27-what-0-2-0-fixes-for-good.md), which looked at what two *versions of qrun* share. This one looks at what *other people's*
scripts and files rely on.

## Answer

The way to the next version and back works, with jobs waiting. Nearly all that people will build on is right as it is. One thing is not, and one is missing:

| Part | What we found | Goes to |
|---|---|---|
| 1 | We say nowhere what stays the same. just, uv, ripgrep and cargo-nextest do | question `2026-12-29-what-stays-the-same-after-0-2-0.md` |
| 2 | Exit code 2 for "the queue cannot be reached" is also what `make` returns whenever a target fails | question `2026-12-29-exit-code-2-or-125-without-a-daemon.md` |
| 3 | The block for agents is what gets copied most and changes most | in the first question |
| 4 | After the release, a build of `main` calls itself 0.2.0 too | criterion in `2026-12-26-publish-the-first-release.md` |
| 5 | Up and back with waiting jobs: nothing lost, doubled or wrong | - |
| 5 | How to go back to an older version is on no page | item in `2026-12-29-what-the-docs-for-users-leave-out.md` |

Neither question holds up the release. Only the second gets harder to answer after it.

## How this was found

The docs, the README and the release files at `ce47b2c`. The program: the installed `qrun`, built from `main` on 2026-12-29 at 14:59; and for the trials of part 5 two
debug builds, *old* from `1d121ca` (2026-12-27, the first that calls itself 0.2.0) and *new* from `main`. Between them lie 3,200 added lines in `src/`. Both are built on pueue 4.0.5.
Each trial had a `QRUN_HOME` and a daemon of its own, on macOS 27.2 (arm64). The readmes, changelogs and policy pages of the other tools were fetched on 2026-12-29 and searched, not read
in full.

## 1. What people will build on, and what others say about it

| What | As we want it? |
|---|---|
| Commands and options | yes |
| Exit codes | the job's own, 125, 130 and 137: yes. 2: see part 2 |
| `status --json` | yes. It is a bare array, so it has no room for a version number, but new fields can be added. `ran_s` is 0 for a queued job. The fields are named only in the docs for whoever builds qrun |
| The saved `.json` | yes. The same |
| The text of `status`, the result line, the notes on stderr | it is text for people and agents and will change. Nothing tells a script to keep off it |
| stdout of `submit`: only the ID | yes |
| `QRUN_GROUP`, `QRUN_CONFIG`, `QRUN_HOME`, the config file | yes. A name in the file that qrun does not know is ignored, so a file for a newer version works with an older one |
| Where the files are | yes |
| The block for agents | see part 3 |

What others say:

- [just](https://github.com/casey/just#backwards-compatibility) promises that later versions break neither a `justfile` nor a working command line, and that there will be no 2.0. What is not ready needs `--unstable`. It supports only the
  current Rust.
- [uv](https://docs.astral.sh/uv/reference/policies/versioning/) raises the second number for a change that breaks something, and the third for all else.
- [cargo-nextest](https://nexte.st/docs/stability/), at 0.9, promises its options, its config file and its output for machines. It leaves out the text for people and all of stderr by name, and says that a newer Rust can be needed in any version.
- [ripgrep](https://github.com/BurntSushi/ripgrep/blob/master/CHANGELOG.md) promises only to be conservative, and lists every break in the changelog under "BREAKING CHANGES". Its 11.0.0 changed the exit codes so.
- [hyperfine](https://github.com/sharkdp/hyperfine/releases) 2.0.0 changed the form of its JSON and gave it a `schema_version` at the same time. Who reads the old form has to rewrite the script.
- [Command Line Interface Guidelines](https://clig.dev/#future-proofing): commands, options, config files and variables are interfaces, changes should add and not alter, and the text for people may change.

What they share, and what fits a small tool below 1.0: name the parts that scripts may rely on, say that text for people is not among them, raise the second number for a break, and put the break first in the
notes of the release. We have a `rust-version` that the CI checks, and no word on when it may rise.

Which of this we promise in public is a product choice about a published interface, so the human decides.

## 2. Exit code 2

```
$ qrun run -- make -f fail.mk            # a target that runs `false`
make: *** [all] Error 1
qrun: task 0 failed (exit 2), waited 0.3s, ran 0.3s, log ...
[exit 2]
$ QRUN_HOME=file/x qrun run -- make -f fail.mk      # a queue that cannot be made
qrun: the daemon is not available: cannot lock file/x/lock: Not a directory (os error 20), log ...
[exit 2]
```

In the first the tests failed, in the second they never ran. [GNU make](https://www.gnu.org/software/make/manual/html_node/Running.html) returns 2 for any error, and `make test` is one of the commands that qrun is for. An agent can read
the difference, as the block says. A script or a CI step that looks only at the code cannot.

Others: [`docker run`](https://docs.docker.com/reference/cli/docker/container/run/) returns 125 when the fault is Docker's daemon, `timeout` 125 when `timeout` itself fails, and [qex](https://github.com/stephenc/qex) 125 when something other than the job stopped it.
qrun has 125 for all its other faults. Its usage errors were moved from 2 to 125 on 2026-12-24, because the README said that 2 is for the daemon. Why the daemon has a code of its own is written
nowhere: it was so in the first commit, when a missing pueue was a common case that a person had to mend. Since pueue is built in, it is rare.

## 3. The block

The text that `qrun instructions` prints lies in other people's repositories, and nobody but them can change it. It changed in several places between 2026-12-27 and today. A project can have a newer or an older block than the qrun of
one of its members. So what an old block says has to go on working, and no doc says so to whoever changes a command.

- The calls in the block of 2026-12-27 and those in today's were run with both builds of part 5: `run` (with `-C`, `-g`, `timeout`, `/usr/bin/time -p` and `MODE=new`), `submit`, `wait`, `cancel`, `status` and `status --json`. Same results and exit codes.
- The heading `## Heavy jobs: use qrun` is what [Agents and sandboxes](../agents.md#the-block-in-agentsmd) tells people to look for when they replace the block. If it ever changes, that page has to name the old one as well, as it does
  for agentq.

## 4. The version number of `main`

`qrun --version` says 0.2.0 for every build since 2026-12-27, and it will after the release until somebody raises it. A bug report asks for the version, so a fault that is in 0.2.0 could not be told from one that is only in `main`.
[qex](https://github.com/stephenc/qex) keeps `0.0.0-dev` on `main`, and a build adds its commit. With us, `0.3.0-dev` in `Cargo.toml` right after the release would do. The step that checks the tag stops a release with such a number.

## 5. Up and back with jobs waiting

Eight jobs in each direction, in a queue of their own. In the first half the two versions share the daemon of the first one. In the second half that daemon is stopped with two jobs running, in two groups, and one waiting, and a
command of the other version starts its own.

| | *old* first, then *new* | *new* first, then *old* |
|---|---|---|
| `status`, `submit`, `cancel` of the second version with the daemon of the first | work | work |
| A `wait` of the first version that goes on meanwhile | exit 0, as the job | the same |
| The same command from the second version | attaches to the queued job | the same |
| `wait` of one version for a job that the other queued, collected or cancelled | right output, exit 3, 0 and 130 | the same |
| The job that waited when the daemon was stopped | runs under the daemon of the second, exit 4 as it should | the same |
| The two that ran then | `killed (exit 137)`, as documented | the same |
| Left over | nothing | three small files in `waited/`, which *old* does not know; the next job that *new* collects deletes them |

So a user can go up and back at any time, as long as both versions can read the queue file of the other.

The install script of a release installs that release, so the way back is `https://github.com/doomedramen/qrun/releases/download/v0.2.0/install.sh`, or `cargo install --locked qrun@0.2.0`. [Installing and running](../installing.md) has only the way up.

For comparison, two tools where the way back is closed: [pueue](https://github.com/Nukesor/pueue/blob/main/CHANGELOG.md) 4.0.0 cannot read the queue of 3.x and starts with an empty one, and [zoxide](https://github.com/ajeetdsouza/zoxide/blob/main/CHANGELOG.md)
0.11.0 turns its database into a new file and removes the old one. If a later pueue does the like again, the rule in [architecture](../architecture.md), "Two versions at once", forbids qrun to take it as it is: a new pueue must read the queue file of
the one before it.

## Still uncertain

- Linux: the trials here ran on macOS only. The turn of 2026-12-27 tried an upgrade there.
- `cargo install qrun@0.2.0` over a newer version, and the address of an older script: nothing is published yet.
- A version with another pueue. It was tried on 2026-12-27 with a changed copy.
