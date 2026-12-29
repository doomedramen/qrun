# A variable with a space in its value is not set, other users may read the logs, and the rest of the docs hold

Date 2026-12-29. Track: docs against code. The question: this is the last look before 0.2.0, which can never be replaced. What do the feature docs, the
architecture, the help texts and the manifest say that is not so, and what can a stranger meet that no doc names?

## Answer

| | What | Goes to |
|---|---|---|
| 1 | `qrun run -- NAME=value CMD`, which the block for agents recommends, fails with exit 127 if the value has a space | `2026-12-29-variable-with-a-space-is-not-set.md`, P2 |
| 2 | Saved logs and results have modes 0755 and 0644; the daemon's directory has 0700 | `2026-12-29-saved-logs-can-be-read-by-other-users.md`, P3 |
| 3 | `--help` says nothing about `<ID>`, `<CMD>` and `--json` | `2026-12-29-help-leaves-arguments-without-a-word.md`, P3 |
| 4 | Stale or missing sentences in the architecture, groups, using and knowledge | mended on this branch |

Nothing found has to hold the release. Part 1 is best done before it, because the block is built into the program.

## How this was found

- macOS (Darwin 27.2.0), a debug build of `a867afa`, a `QRUN_HOME` of its own, about 40 short jobs.
- Read: the feature docs without their lists of tests, except the end of daemon.md; the architecture, the knowledge and the goals; the decisions since 2026-12-26 (their "Decision" part); `main.rs`, `project.rs`, `waited.rs`, `watch.rs`, `fmt.rs`,
  `status_last.rs`, nearly all of `cmd.rs`, most of `config.rs`, `daemon.rs`, `launch.rs`, `sandbox.rs`, and the start of `lost.rs` and `pueue.rs`; both workflows, `install.sh`, `scripts/q`.
- A script looked up 632 links and their headings, and another one compared the messages that the docs quote with the strings in `src/`. No link was broken and no quoted message was missing.

Not checked: Linux and containers, where only code and docs were compared; `jobs.rs`, `tree.rs`, `results.rs`, `deadlock.rs`, `holders.rs`, `stopped.rs` and `tail.rs` against their docs; a full disk, a crash, an upgrade and a sandbox. The README, using, agents
and installing were checked sentence by sentence by a reviewer the same day, and served here only for comparison. No test suite was run but `tests/docs.rs`.

## 1. A variable with a space

```
$ qrun run -- RUSTFLAGS="-C target-cpu=native" printenv RUSTFLAGS
/bin/sh: RUSTFLAGS=-C target-cpu=native: command not found       (exit 127)
$ qrun run -- env RUSTFLAGS="-C target-cpu=native" printenv RUSTFLAGS
-C target-cpu=native                                             (exit 0)
```

The same with `A=x*y`, `A=a;b`, `A={1}`, `A=a#b`, `A=~/x` in quotes and `A=é`. `MODE=new` and `A=` work. `quote` in `src/quote.rs` quotes the argument as a whole, and `'NAME=value'` is no assignment for a shell.
The test `a_job_can_begin_with_a_variable_or_be_a_builtin_of_the_shell` has only `QRUN_TEST_A=1`.

## 2. Who can read the logs

`logs/` was made `drwxr-xr-x`, a log and its `.json` `-rw-r--r--`, with umask 022. The `.json` has the command line. The home folder here is `drwxr-x---` with group `staff`. Reading as another user was not tried.

## 3. The help texts

All of them are true. Three things have no description. The manifest is right: description, keywords, categories and the link to the repository, and `cargo package --list` gives the files that the architecture names.
There is no changelog, and the draft release has no notes (`--notes ""` in `scripts/release`); no doc promises either.

## 4. What was mended

- [Architecture](../architecture.md): what qrun stores itself (the files for waits, projects and jobs were missing), the crates `libc` and `unicode-width`, what `main.rs` and `config.rs` do, seven files that the table of parts lacked, that the config is read
  under the lock and not before it, and which programs `cargo test` needs (`git` for `tests/integration.rs`, `shasum` and `curl` for `tests/install.rs`, `perl`).
- [Groups](../features/groups.md) and [using](../using.md): a misspelled name in the config file is ignored without a word. The human decided on 2026-12-26 that it stays so, and only the knowledge said it. Seen: with `[group]` and
  `gpu = 3` the second job in `gpu` is `1 ahead`.
- [Knowledge](../knowledge.md): `qrun instructions` is there, not planned.

## 5. What held, of the things that are new since 2026-12-26

- The line of a stopped `run` or `wait`, with 143 after TERM and 129 after HUP. The note on an attached job.
- `log` of a running job; `wait` and `log` of a saved result; exit 130 is documented and was not tried, 137 for a running job was.
- `status`: the project, a worktree, a folder in no repository, 80 columns, the repeated line, `--json`. `--watch` in a terminal, and its refusal without one and with `TERM=dumb`.
- `waited/` and `projects/` are empty once all jobs are collected.
- What a job sees: `PUEUE_GROUP`, `PUEUE_WORKER_ID`, `QRUN_HOLDERS`, and none of the daemon's own `NO_COLOR` and `HOME`.
- The decisions since 2026-12-26: no point was found that the code does not follow. `docs/releasing.md`, which one of them names, is the work of `2026-12-26-rehearse-the-release.md`.
