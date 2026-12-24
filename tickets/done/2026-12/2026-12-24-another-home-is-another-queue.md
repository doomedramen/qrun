---
title: Keep one queue for a user when a command has another HOME
status: done
milestone: 2. Hardened
priority: P1
area: queue
created: 2026-12-24
raised-by: agent
owner: loop-implementer
branch: 2026-12-24-another-home-is-another-queue
rejections: 1
---

## Problem

Without `QRUN_HOME`, qrun finds its queue through `HOME` (`home` in `src/config.rs`). A command with another
`HOME`, such as one in a test script that sets it to a temporary folder, or of an agent with a home of its own,
starts a second daemon with a second `heavy`. Its jobs run beside those of everybody else, and both
reports look normal. `docs/goals.md` lists overlap past the limit under "Must never happen", and
`docs/features/daemon.md` promises one daemon for each `QRUN_HOME` without a word about `HOME`.

It takes an unusual caller, but nothing tells anyone that it happened.

To see it, in an empty folder, with `QRUN_HOME` not set and `qrun` a copy of the release build:

```
mkdir a b
HOME=$PWD/a ./qrun run -- sh -c 'date; sleep 3; date' &
HOME=$PWD/b ./qrun run -- sh -c 'date; sleep 3; date'; wait
```

Both print the same times. Afterwards stop the two daemons: the process id is in
`{a,b}/.local/state/qrun/pueue.pid`, the launchd label in `launchd.plist` beside it.

Evidence: `docs/research/2026-12-24-what-names-the-queue.md`, part 1.

## Acceptance criteria

- [x] It is decided, by the procedure in `docs/decisions/README.md`, what names the queue when `QRUN_HOME` is not
      set, and recorded.
- [x] Two commands of one user with different `HOME`s and no `QRUN_HOME` do not run two jobs of a group with
      limit 1 at once. If the decision is to allow it, the command says on stderr that it uses another queue.
- [x] `docs/features/daemon.md`, `docs/architecture.md` ("Where data lives") and the README say what names the queue.
- [x] A test shows it without touching the queue of the user who runs the tests.

## Notes

- Proposed: take the folder from the user database (`getpwuid`), and `HOME` only where the user has no entry
  there. `QRUN_HOME` stays the way to a queue of one's own.
- Consider: whoever sets `HOME` to keep a trial apart then lands in the real queue; a sandbox may allow
  writing only below its own `HOME`; the config file and the logs may follow `HOME` or not; and an older
  qrun beside the new one still goes by `HOME` (`docs/architecture.md`, "Two versions at once").
- The test cannot use the real folder of the user. A function that is given `HOME` and the entry of the user
  database can be unit-tested.

## Log

- 2026-12-24: filed from the research turn on job queues.
- 2026-12-24 (orchestrator): area `queue` instead of `daemon`: it changes how a command finds and reaches the queue.
- 2026-12-24 (implementer): the user database names the queue, `HOME` only where that gives no folder that exists
  (`user_home` in `src/config.rs`; `docs/decisions/2026-12-24-the-user-names-the-queue.md`). The lock, the logs
  and the config file go with the queue. Docs: daemon, groups, architecture, README.
  - Tried in throwaway `ubuntu:24.04` containers, with a user of its own and debug builds of `main` (`a24758a`) and of
    this branch. Two `HOME=/a|/b qrun run -- sh -c 'date ...; sleep 2; date ...'` at once:
    before, both start 19:31:43.52 and end 19:31:45.53. After, 19:31:53.31 to 55.31 and 19:31:55.46 to 57.46, and
    the second says `1 ahead`.
  - Same trial, after: a job that calls `HOME=/a qrun run` in its own group is refused (exit 125; before, the inner job
    ran beside it). `two = 2` in the user's config holds for callers with another `HOME`. A user without an entry,
    and one whose folder does not exist, use `HOME` as before. With a folder that is not writable: one
    line, exit 2; with `QRUN_HOME` it works.
  - Tests: `another_home_is_the_same_queue` (runs itself under two `HOME`s and compares paths only),
    `home_counts_only_without_a_folder_in_the_user_database`, `the_user_database_is_read`,
    `default_places_and_those_of_qrun_home`. Pass on macOS and on Ubuntu 24.04 (`cargo test --lib config::`, 11 passed).
  - Removed `default_directories` from `tests/integration.rs`: it started qrun without `QRUN_HOME` under a private
    `HOME`, which would now reach the queue of whoever runs the tests.
  - Checks on macOS: `cargo build`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check` pass;
    `scripts/q run -g heavy -- cargo test`: exit 0, 134 integration tests and 4 of `scripts/q` passed, none failed.
- 2026-12-24 (implementer, second round). Reasons from the review, and what was done:
  1. Root with a user's `HOME` overlaps silently. Root keeps its own queue, and every command whose `HOME` is another user's
     home says so on stderr (`other_users_home` in `src/config.rs`). Record, `daemon.md`, `architecture.md` and README say it.
  2. System accounts with a folder that is not theirs: `HOME` counts where the folder is neither owned by the user nor
     writable. A home that may not be entered is now exit 2: `queue` in `src/cmd.rs` reads the config after it has the lock.
  - Tried in throwaway `ubuntu:24.04` containers with real `sudo` (`env_keep += "HOME"`), debug builds of `main` (`15d6248`)
    and of this branch. The user's `run` and `sudo qrun run` of `date; sleep 2; date; id -u`, 0.7 s apart:
    `main` attaches root to the user's job, which prints the user's id; the branch runs 33.46 to 35.46 and 34.16 to 36.16 (id 0)
    and prints the line. With `QRUN_HOME` or `sudo -H` no line. `qrun run -- sudo id -u` prints 0 in the user's queue.
    Root first, then the user: `main` exit 2, the branch exit 0.
  - Same containers: accounts with home `/` and `/dev` and a writable `HOME`: exit 0. Home below a folder of mode
    700: `cannot lock ...`, exit 2; with `QRUN_HOME` alone `bad config: cannot read ...`, exit 125; with `QRUN_CONFIG` too, exit 0.
    `unshare -r qrun run` of a user stays in the user's queue.
  - Tests: `home_counts_where_the_folder_is_neither_owned_nor_writable`,
    `root_with_the_home_of_a_user_is_told_of_the_other_queue`, `a_closed_home_folder_is_a_daemon_that_cannot_be_reached`.
  - Not tried: qrun in a macOS sandbox that hides the user database (a build without `QRUN_HOME` must not run on this Mac),
    system accounts and `sudo` on macOS, systemd.
  - Checks on macOS: `cargo build`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check` pass;
    `scripts/q run -g heavy -- cargo test`: exit 0, 135 integration tests and 4 of `scripts/q` passed, none failed.
- 2026-12-24 (implementer, third round). Rebased onto `2026-12-24-small-cli-faults` (`7328e52`), then onto `main` once it had it.
  Reasons from the brief, and what was done:
  1. The conflicts, each settled so that both changes stay:
     - `README.md`: "An empty variable counts as not set" stays, and the item on one queue per user follows it.
     - `docs/architecture.md`: the item on messages names both exceptions, usage errors (clap's text) and the line about a `HOME` of
       another user, which goes to stderr.
     - `src/config.rs`: `config_path` goes through `own_places`, which now reads `QRUN_CONFIG` with `variable`, so an
       empty one counts as not set. The imports are those of both.
     - `src/main.rs`: first the parsing, where a usage error exits 125, then the line about `HOME`, then the group. So a usage
       error prints only clap's text.
  2. The record says that the user's own `run` "can fail" after root's job, and when (2 of 4 trials of the review).
  3. `fakeroot` and a shared, world-writable home folder are in the record and in `daemon.md`, with `QRUN_HOME` as the way out.
     Both are the review's findings, not tried again here.
  - Where the changes meet: `another_home_is_the_same_queue` now also runs with `QRUN_HOME` and `QRUN_CONFIG` empty under another
    `HOME`. With `var_os` in place of `variable` for `QRUN_CONFIG` it fails.
  - Checks on macOS, before the last rebase, which brought in only ticket files and `STATUS.md`: `cargo build`,
    `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check` pass; `scripts/q run -g heavy -- cargo test`: exit 0,
    139 integration tests and 4 of `scripts/q` passed, none failed.
- 2026-12-24 (merger): approved by review and merged. Changed: without `QRUN_HOME` the user names the queue, not
  `HOME`, and a command whose `HOME` is another user's home says so on stderr. After rebasing onto `main`:
  `cargo build`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check` and `cargo run -- status` exit 0,
  the last showing the same queue as `qrun status`; `scripts/q run -g heavy -- cargo test` (task 269) exits 0,
  145 + 4 tests passed.
