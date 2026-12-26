---
title: Lose no job without a word when qrun submit is process 1, and say how to get past a lost daemon
status: done
milestone: 2. Hardened
priority: P2
area: daemon
created: 2026-12-25
raised-by: agent
owner: loop-implementer
branch: 2026-12-25-submit-as-the-first-process-of-a-container
rejections: 1
blocked-by: 2026-12-25-daemon-dies-with-the-run-that-started-it.md, 2026-12-24-linux-second-daemon-beside-a-lost-one.md
---

## Problem

When process 1 of a process-id namespace ends, the kernel ends everything in it. If that process is
`qrun submit`, the daemon it started and the job end with it. `submit` prints an id, exits 0, and the job is
lost without a word. `src/sandbox.rs` notices bubblewrap by the kernel's death signal, which is not set here.

Seen in the review of `2026-12-24-linux-daemon-outlives-its-caller`:

- `bwrap --unshare-pid --as-pid-1 -- qrun submit ...`: an id, exit 0, the job is lost.
- `docker run IMAGE qrun submit ...`: an id, exit 0, and the container ends with it.

Neither is in the list "Not recognised" in `docs/features/daemon.md`, nor in the decision record
`docs/decisions/2026-12-25-no-daemon-where-the-sandbox-kills-it.md`.

A second case, by reading only: a command that uses a daemon which already runs in another sandbox gets no
warning, though its job ends when that sandbox does.

Three small points about the refusal beside a lost daemon, from the review of `2026-12-24-linux-second-daemon-beside-a-lost-one`:

- The line names the process, but not that its directory is gone, nor that `kill PID` is the way out (`launch_and_wait` in `src/daemon.rs`, on macOS too). After `kill PID` the next command works (tried on Linux).
- By reading: if the lost daemon ends during the wait and the new one is slow, the line still names the old process, because `from` is not cleared on `Launched::Started`.
- `is_daemon` in `src/lost.rs` accepts any program whose name begins with `qrun`. A foreign `qrunner daemon` with the same `HOME` would block all work. `qrun` or `qrun-*` is enough.

And the other way round: if `qrun daemon` itself is process 1 of a container, the result of a job that leaves something
running is lost. `docker run ... qrun daemon`, then in it `qrun run -- sh -c 'sleep 200 & echo done; exit 3'` prints
`result unknown (exit 125)` in place of `failed (exit 3)`. Process 1 becomes the parent of what the job has left;
`ProcessGroupChild::try_wait` in the crate `process-wrap` reads the exit code of the first process, sees more children in
the group, and forgets the code. pueue logs `Child 0 failed with io::Error`. What was left is ended all the same
(`is_lost` in `src/results.rs`). qrun itself never starts a daemon so. Seen with `ubuntu:24.04`.

## Acceptance criteria

- [x] `submit` as process 1 that would start a daemon of its own does not print an id with exit 0 for a job that
      cannot survive it. It refuses or warns, in the way the decision record chose for bubblewrap.
- [x] `run` as process 1 works as before: the job has ended when `run` does.
- [x] A shell, an init program or a harness as process 1, with qrun under it, gets no new message.
- [x] A daemon outside the namespace that can be reached is used as before.
- [x] The case of a daemon in another sandbox is tried once on Linux, within the rule of `.loop/local.md`. Then it
      is fixed if that is simple, or listed in `docs/features/daemon.md` as not recognised.
- [x] The refusal beside a lost daemon says in one line that its directory is gone and what to do, on both systems, and doing it works. It never names a process that has ended.
- [x] A program that is not qrun but whose name begins with `qrun` is not taken for a lost daemon.
- [x] With `qrun daemon` as process 1, a job that leaves something running has its own result, or `docs/features/daemon.md`
      says that `qrun daemon` is not to be process 1.
- [x] `docs/features/daemon.md` and the decision record say what holds. A test on Linux fails on the commit before
      the change.

## Log

- 2026-12-25: filed from the review of `2026-12-24-linux-daemon-outlives-its-caller`.
- 2026-12-25: took in the follow-ups of `2026-12-24-linux-second-daemon-beside-a-lost-one`, small and in the same files.
- 2026-12-25 (orchestrator): took in `2026-12-25-result-lost-when-the-daemon-is-process-1`, small and about the same case, process 1 of a container.
- 2026-12-25 (implementer): done.
  - `submit` as process 1 that finds no daemon starts none: one line, exit 2, which says to use `qrun run`
    (`Fate::KilledWithProcess1` in `src/sandbox.rs`). Other commands start one as before. A `submit` with the kernel's death
    signal still gets the line about the sandbox.
  - A lost daemon: the line says that its directory is gone and gives `kill PID`. It is printed only right after the process was
    seen again, so no old number is kept (`launch_and_wait`; by reading, no test makes that race). A daemon that starts after the
    lost one has ended gets 10 seconds of its own. The name has to be `qrun` or `qrun-...`
    (`only_the_daemon_itself_is_taken_for_one`).
  - Only documented: `qrun daemon` as process 1, `docker run --init IMAGE qrun submit`, a daemon in another sandbox.
  - Tried in `ubuntu:24.04` containers: `docker run IMAGE qrun submit -- sleep 5` gave an id and exit 0 before, now the line and
    exit 2, also through `bash -c`. `submit; wait` in a shell and `run` give the job's own result. With `--init`, `submit` gives an
    id and exit 0. `qrun daemon` as process 1 gives `result unknown (exit 125)` for a job that leaves a `sleep`, with `--init`
    `failed (exit 3)`.
  - Tried in the Linux machine: a daemon below `unshare --user --map-root-user --pid --fork --mount-proc`, and a `submit` from
    outside: id, exit 0, no warning. Once that namespace had ended, `wait` said `killed (exit 137)`.
  - With `src/` of `main` on Linux, `cargo test --test integration -- a_submit_that_would whose_directory_is_gone`: both fail. With the
    change both pass, so the first one is not skipped there.
  - `scripts/q run -g heavy -- cargo test`: macOS exit 0 (213 in `tests/integration.rs`), Linux exit 0 (211).
    `cargo build`, `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check` pass.
- 2026-12-25 (orchestrator): review: reject, for one false statement in the docs. `docs/features/daemon.md` says that a `submit` through `sh -c` with this one command is refused too. Where `sh` is dash (Debian, Ubuntu) the shell stays process 1: an id, exit 0, and the job is lost, as before. The code holds. Also to put right: the line about a lost daemon says "deleted or moved" where only the files in the directory are gone.
- 2026-12-25 (implementer): both points of the review.
  - Point 1: `docs/features/daemon.md` and the decision record say that the refusal holds through a shell only where the shell
    replaces itself with the command. `sh -c` on Debian and Ubuntu is listed under "Not recognised". `submit-wait.md`, the README and
    the comments in `src/` do not say it wrong.
  - Tried with `docker run --rm IMAGE`, `ubuntu:24.04` and `debian:stable-slim` alike: `sh -c 'qrun submit -- ...'` gives an id and
    exit 0, and the job never ends; `bash -c` with the same and `sh -c 'exec qrun submit -- ...'` give the line and exit 2.
    On `ubuntu:24.04`, `sh -c 'qrun run -- ...'` gives the result of the job.
  - Point 2: the line is now `process 123 still runs as the daemon, but cannot be reached: its files may be gone, or it is slow to
    start (try again; if that does not help, kill 123 ends it and its jobs, and the next command starts a new one)`. `kill` first
    is the wrong advice for a daemon that is only slow, so the line begins with trying again, which does no harm beside a lost one.
  - Tried on macOS with `rm -rf daemon/*`: two commands gave that line and exit 2, and after the `kill` the next one worked.
    `a_daemon_whose_directory_is_gone_gets_no_second_one` (Linux) has that case too now. A slow daemon was not tried.
  - `cargo build`, `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check` pass. `scripts/q run -g heavy -- cargo test`,
    rebased onto a494378: Linux exit 0 (214 in `tests/integration.rs`). macOS exit 101, 215 passed and
    `the_next_job_starts_once_nothing_is_left_of_the_one_before_it` failed. Before that rebase macOS gave exit 101 once
    (`a_job_can_leave_something_running_on_purpose`) and exit 0 once (213). Both tests also fail now and then with the code of `main`:
    filed as `2026-12-25-two-tests-fail-now-and-then-on-macos`.
  - Once more on macOS, for the reason above and with nothing changed but ticket files: `cargo test` exit 0 (216).
- 2026-12-26 (merger): review approved d743523 ("approve with changes"; follow-ups are in `2026-12-24-tests-for-the-daemon`). `submit` as process 1
  starts no daemon that would end with it, the line about a lost daemon says what to do, and the docs say what is not
  recognised. Rebased onto 713d7a7. `cargo build`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check` and
  `cargo test --no-run` exit 0. `scripts/q run -g heavy -- cargo test` (task 646): exit 0, 216 in `tests/integration.rs`, 4 more. Done.
