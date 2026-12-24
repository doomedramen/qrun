---
title: Let the daemon end itself when idle, so that an upgrade takes effect
status: done
milestone: 2. Hardened
priority: P1
area: daemon
created: 2026-12-24
raised-by: agent
owner: loop-implementer
branch: 2026-12-24-daemon-upgrade
rejections: 1
---

## Problem

After an upgrade of qrun, the daemon of the old version keeps running until the machine
restarts, so a fix in the daemon's part never arrives. One daemon serves the agents of several
projects, and stopping it kills their jobs, so a newer command must not replace it. What happens
instead is decided: `docs/features/daemon.md` ("After an upgrade") and
`docs/decisions/2026-12-24-daemon-ends-itself-when-idle.md`. It is not built.

An upgrade also changes the path or the build that launchd's definition names, and replacing
that definition has two faults (`launchd()` in `src/launch.rs`), see the last two criteria.

## Acceptance criteria

- [x] A daemon that has held no unfinished task for 10 minutes ends as it does on SIGTERM. A
      finished task that nobody collected does not keep it alive, and `wait` still gives its
      result from the next daemon.
- [x] A queued, running, paused or stashed task keeps it alive, however long.
- [x] No job is lost, killed or run twice when commands queue jobs at the moment the daemon
      ends itself. The daemon holds the commands' lock file from its last look until its end. The
      test shortens the 10 minutes in a way that is not a documented setting.
- [x] A command that meets a running daemon of another build uses it and never signals it. Tested
      with a job of "another agent" running: the job ends with its own code.
- [x] If the greeting of the daemon names a pueue version that this qrun does not know, the command
      sends nothing more: one line as in `docs/features/daemon.md`, exit 2. The choice is a function
      of its own with a unit test; the relay in `tests/integration.rs` can stand in for such a daemon.
- [x] The README ("Install") says how to upgrade: install the new version, nothing else. It says that
      the daemon ends by itself, and that a daemon from before this change does not.
- [x] When qrun removes an old launchd definition and launchd answers
      `Boot-out failed: 3: No such process`, the definition is gone, as wanted: the command goes on
      and launches the daemon. Today it gives up with exit 2: `qrun: the daemon is not available:
      launchd keeps an old definition of it: Boot-out failed: 3: No such process`.
- [x] When launchd refuses a new definition (`bootstrap`, as from inside a sandbox), the one that was
      loaded before can still be started afterwards. Today `launchd.plist` is deleted and the old
      definition is unloaded before launchd has accepted the new one.
- [x] Each behaviour has a test that fails on the commit before the change. (Exceptions: the
      daemon of another build was already left alone before; two unit tests are of new functions. See the log.)

## Notes

- `connect` in `src/pueue.rs` reads the greeting and does not look at it.
- Which files both versions share, and what may not change in them: `docs/architecture.md`, "Two
  versions at once".
- Never try this on the machine's own daemon: it holds the jobs of other projects. Use a
  `QRUN_HOME` of your own.
- The unreadable queue file, once part of this ticket, is now
  `2026-12-24-unreadable-queue-file.md`.

## Log

- 2026-12-24: filed, together with the case of a daemon crash.
- 2026-12-24: the human moved the crash into milestone 1, as
  `2026-12-24-daemon-crash-overlap.md`; this ticket kept the upgrade.
- 2026-12-24: plan of milestone 2: the behaviour decided. The unreadable queue file and two leftovers
  of the crash ticket moved to a ticket of their own. The criterion on a refused definition came from
  `2026-12-24-say-when-a-sandbox-blocks-qrun.md` (first seen in the review of
  `2026-12-24-daemon-reduced-priority.md`: with the daemon stopped, a second path of the binary under
  `sandbox-exec` exited 2, and the original path could then not start the daemon from that sandbox).
- 2026-12-24: criterion on `No such process` added by the orchestrator. Seen once in the test
  `the_queue_goes_on_after_the_daemon_was_stopped`, when something else unloaded the job at the same
  moment.
- 2026-12-24: implemented.
  - Idle end: a thread in the daemon (`end_when_idle` in `src/daemon.rs`) looks every 10 seconds. It
    takes the commands' lock without waiting, looks once more, and sends its own process SIGTERM with
    the lock held. `last-id` tells it of a job that came and went between two looks. If the shutdown
    hangs, the process exits after 5 seconds, because commands wait for the lock without a limit. The
    tests shorten the 10 minutes with a file `idle-ms` in the daemon's directory.
  - Greeting: `speaks` and `SPOKEN` in `src/pueue.rs`.
  - launchd: `launchctl bootstrap` gives the same error 5 to a sandboxed caller and for a label that is
    already loaded, and `bootout` works inside a sandbox. So the new definition is first loaded under
    `LABEL.trial`, without starting anything, before the old one is unloaded.
    `Boot-out failed: 3: No such process` counts as unloaded.
- 2026-12-24: evidence, on macOS. Not run on Linux by hand; the CI does that.
  - The seven new integration tests, 3 rounds of
    `cargo test --test integration -- ends_itself idle unfinished_task another_build refused_definition unknown_version`:
    `7 passed` each, about 10 s. In the race test jobs came 17 to 20 times while the daemon held the
    lock, with 28 to 33 daemons, and each job ran once.
  - The same tests on the sources of `main`: 6 failed. The one that passes is
    `a_command_uses_the_daemon_of_another_build_and_leaves_it_alone`: the commit before did that
    already, so this test only guards it.
  - The two unit tests are of functions that are new (`speaks`, `unload`), so they do not compile there.
    `unload` is tested on the answer of the real launchd for a label that it does not know.
  - With the lock given back before SIGTERM, `a_daemon_that_ends_itself_keeps_the_commands_out` fails;
    with 100 ms more in that gap, the race test fails with `killed (exit 137)`.
- 2026-12-24: checks on the finished branch: `cargo build`, `cargo clippy --all-targets -- -D warnings`
  and `cargo fmt --check` clean; `cargo test` through the queue: exit 0, 46 unit, 90 integration and
  6 `scripts/q` tests passed, 36 s in all.
- 2026-12-24: back from review. Reason to address: criterion 2 fails, because a daemon can end itself
  while its own job runs. `idle()` asks whichever daemon answers at the socket path. When the
  daemon's directory is moved or deleted during a job and a second daemon starts there, the first
  takes the second's empty queue for its own and kills its job.
  - Rebased onto `main` at `cb26be3` (conflicts only in imports and in one table of `docs/architecture.md`).
  - Fix: `idle()` in `src/daemon.rs` counts only if `daemon.lock` at the path is still the file that
    this daemon holds (device and inode). It looks after the answer, because a second daemon makes its
    lock file before its socket. Both looks use it, also the last one under the commands' lock.
  - Consequence, now in `docs/features/daemon.md`: such a daemon stays until it is ended by hand.
  - New test `a_daemon_whose_directory_was_moved_does_not_end_under_its_job`: a daemon started by hand,
    a job of 4 s, `daemon/` moved, `qrun status`. Without the check it fails with `the job was killed`;
    with it, 10 of 10 rounds pass. An early form of the test failed when it moved the directory before
    the job had recorded itself there; it now waits for a sign from the job.
  - Two older tests of this ticket failed once each in repeated rounds:
    `an_idle_daemon_ends_itself_and_keeps_the_results` (`daemon_pid()` was `None`) and
    `a_daemon_that_ends_itself_keeps_the_commands_out` (`seen only 1 times`). What is known of the
    causes is in `2026-12-24-two-unsteady-tests-of-the-idle-daemon.md`. Not changed here.
  - Checks: `cargo build`, `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check` clean;
    `cargo test` through the queue: exit 0, 47 unit, 103 integration and 6 `scripts/q` tests passed.
    Not run on Linux.
- 2026-12-24: closed by the merger. An idle daemon ends itself, so that an upgrade takes effect, and the old launchd definition is kept until launchd takes the new one. Review: approve, no follow-ups (first review rejected, reason fixed). After the rebase onto `main`: `cargo build`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check` and `cargo run -- status` exit 0; `scripts/q run -g heavy -- cargo test` exit 0, 56 unit, 114 integration and 6 `scripts/q` tests passed.
