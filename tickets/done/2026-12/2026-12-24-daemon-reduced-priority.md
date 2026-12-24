---
title: Launch the daemon through the operating system, at full priority
status: done
milestone: 1. Agreed behaviour
priority: P1
area: daemon
created: 2026-12-24
raised-by: human
owner: loop-implementer
branch: 2026-12-24-daemon-reduced-priority
rejections: 0
blocked-by: 2026-12-24-built-in-daemon.md
---

## Problem

A daemon started from an agent's shell takes on that shell's priority and sandbox, and
passes both to every job of every agent. A daemon that launchd starts without a
`ProcessType` is throttled: under load its jobs got 7 to 13 times less CPU than a shell
(`docs/research/2026-12-24-queued-job-priority.md`), which makes benchmark results
wrong. `docs/features/daemon.md` ("How it is launched") says how it has to be. The
ticket `2026-12-24-built-in-daemon.md` starts it as a plain detached process.

## Acceptance criteria

- [x] macOS: launchd launches the daemon with `ProcessType` `Interactive`. Nothing is
      written to `~/Library/LaunchAgents`.
- [x] macOS: `ps -o pri=` of a queued job shows 31, the value of an ordinary process,
      also when the command that started the daemon ran at reduced priority
      (`taskpolicy -c utility qrun ...`). Compare with 31 and not with the test's own
      shell, which may be throttled itself.
- [x] macOS: the daemon is started by a command inside a sandbox (`sandbox-exec`) that
      forbids writing to one directory. A job queued from outside the sandbox can write
      there.
- [x] macOS: when launchd refuses, as it does to a caller inside a sandbox, one line says
      so and that `qrun` has to be allowed to run outside the sandbox, exit 2, and no plain
      process is started (`docs/features/daemon.md`, "Errors").
- [x] macOS: where there is no graphical login (no `gui/<uid>` domain, as over SSH) the
      `user/<uid>` domain is used. The log says whether this was run for real or only
      unit-tested.
- [x] A daemon that answers is used as it is, whichever `qrun` binary started it: a start
      never stops or replaces a running daemon. Only when none is running is a definition
      left in launchd by an earlier start, or by another path of the binary, replaced.
- [x] Linux: a transient systemd user unit when a user manager answers, otherwise the
      detached process. The choice is unit-tested; runs on Linux follow in milestone 2.
- [x] Two `QRUN_HOME`s have two daemons and two launchd labels. After `cargo test`,
      launchd holds no label of a test, in the `gui/<uid>` or the `user/<uid>` domain.
- [x] Each behaviour has a test where one is possible. Where none is, the log names the
      command that was run by hand and its result.
- [x] The "not yet built" notes are gone from `docs/features/daemon.md` and
      `docs/architecture.md`. `README.md` has a short paragraph on sandboxes
      (`docs/features/daemon.md`, "Sandboxed agents"): the setting for Claude Code, Codex
      and Cursor, what it opens, and that Codex with network access on can reach the
      daemon with no setting.
- [x] The daemon keeps neither the starter's umask, `ulimit -n`, nice value nor ignored
      SIGQUIT: a job from a normal shell shows the normal values after the daemon was
      started under `umask 077; ulimit -n 300; nice -n 5`. Reset them in `spawn`
      (`src/daemon.rs`), or correct "keeps nothing" in `docs/features/daemon.md`.
- [x] macOS: a queued job's open-file limit (`ulimit -n`) is not launchd's default of 256
      but as high as the system lets the daemon set it. Measured on 2026-12-24: 256 in a job
      of a launchd-started pueue, 1048576 in the agent shell that queued it. A test suite
      that passes in the shell can fail in the queue for this reason alone.
      `docs/features/daemon.md` ("Jobs") says what a job gets.

## Notes

- `docs/decisions/2026-12-24-built-in-daemon.md`, and the proof,
  `docs/research/2026-12-24-built-in-daemon-proof.md`.
- `ps -o pri=` shows 20 for a throttled job and 31 for an ordinary shell.
- Never touch the launchd job `dev.qrun.pueued`: it is the machine's shared pueue
  daemon, and jobs of other projects run in it.

## Log

- 2026-12-24: filed, as a warning and a LaunchAgent for people to install.
- 2026-12-24: parked. The human asked whether this suits other people; it does not.
- 2026-12-24: the human answered: qrun carries its own daemon, built right after the
  rename. Rewritten as the part that launches it.
- 2026-12-24: research on agent sandboxes (`docs/research/2026-12-24-agent-sandboxes.md`),
  facts for whoever works this. All were run on macOS 27.2.1.
  - launchd refuses `launchctl bootstrap` from every `sandbox-exec` profile that does not
    name `job-creation`, even from a bare `(allow default)`. For the criterion on a sandbox
    that forbids writing to one directory, the test profile needs `(allow job-creation)`:
    with it the job started at priority 31 and could write there. A profile without it is
    the test for the criterion "when launchd refuses".
  - `launchctl bootstrap` exits 5 when refused. `launchctl load` exits 0 although it failed.
  - `launchctl kickstart gui/<uid>/<label>` of a job that is already loaded works from inside
    profiles like those of Claude Code and Codex, and the job runs outside the sandbox. So
    if the definition stays loaded, a sandboxed command that can reach the socket can bring
    a stopped daemon back. Try it before `bootstrap`.
  - For the README paragraph: the setting for each harness, what it exposes, and that Codex
    with network access on can reach the daemon with no setting are in the finding ("What
    a user has to allow", "What it means for qrun").
- 2026-12-24: the criterion on a refusal by launchd corrected after that research. It said
  to run `qrun status` once in a terminal, which does not help inside a sandbox.
- 2026-12-24: from the review of `2026-12-24-built-in-daemon.md`: with the daemon started
  under `umask 077; ulimit -n 300; nice -n 5`, a job from a normal shell showed
  0077/300/5. launchd may cover macOS; the detached start on Linux stays affected.
- 2026-12-24: criterion on the open-file limit added, from a check on the machine's queue.
- 2026-12-24: built. `src/launch.rs` launches the daemon (launchd, systemd user unit or detached
  process); `start` in `src/daemon.rs` calls it. Choices are in
  `docs/decisions/2026-12-24-launch-details.md`. Evidence:
  - `agentq run -g heavy -- cargo test`: exit 0, 27 unit and 34 integration tests passed.
    `cargo build`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check`: exit 0.
  - Tests in `tests/integration.rs`, module `launchd`: priority 31 after a start under
    `taskpolicy -c utility`; umask, `ulimit -n`, nice value and SIGQUIT after a start under
    `trap '' QUIT; umask 077; ulimit -n 300; nice -n 5`; sandbox with one closed directory;
    refusal by launchd; restart from a sandbox; another path of the binary; a daemon whose
    directory was deleted; two homes. Every test checks at its end that launchd holds none of
    its labels, in both domains. After the run, `launchctl print gui/501` and `user/501` listed
    no label of a test.
  - `user/<uid>` domain: the choice is only unit-tested, because this Mac is logged in
    graphically. The definition qrun wrote was run there for real, by hand (`launchctl bootstrap
    user/501 .../launchd.plist`): `qrun run` used that daemon, the job had priority 31 and 61440
    open files. After it was stopped, the next command moved it to `gui/501`. The domain refuses
    a definition without `LimitLoadToSessionType` `Background` (exit 5).
  - `launchctl bootout` of a job that still runs returns before the job is gone, and a `bootstrap`
    right after it failed with exit 5. qrun only unloads jobs that have ended.
  - Linux: the choice, the `systemd-run` arguments and the detached process are unit-tested (on
    macOS). `src/launch.rs` alone passed `cargo check --tests` for `x86_64-unknown-linux-gnu` and
    `aarch64-unknown-linux-musl`; the whole crate was not checked, as there is no C compiler for
    Linux here. Nothing was run on Linux.
  - A detached daemon on Linux cannot raise a nice value or a hard limit again; the doc says so.
  - Raised: `2026-12-24-macos-protected-folders.md`, `2026-12-24-linux-logout-ends-the-daemon.md`.
- 2026-12-24: rebased onto `main` with the typed client. Conflicts in `docs/architecture.md`,
  `docs/features/daemon.md` and `tests/integration.rs`; both sides kept, "not yet built" notes on
  the client and the launch dropped. The new client and the launch agree: a daemon that accepts a
  connection but does not answer (frozen) is not launched again, and neither is one that cannot
  be connected to while it holds `daemon.lock`.
  After the rebase: `agentq run -g heavy -- cargo test` exit 0 (27 unit, 42 integration tests, the
  frozen daemon among them, under launchd); `cargo build`, `cargo clippy --all-targets -- -D warnings`
  and `cargo fmt --check` exit 0; launchd held no label of a test afterwards, in either domain.
- 2026-12-24: merged and closed. The daemon is launched by launchd or a systemd user unit, with a
  detached process as the fallback (`src/launch.rs`). After rebasing on `main`: `cargo build`,
  `agentq run -g heavy -- cargo test` and
  `cargo clippy --all-targets -- -D warnings && cargo fmt --check` all exit 0. Review verdict:
  approve with changes; the follow-up is a criterion in
  `2026-12-24-say-when-a-sandbox-blocks-qrun.md`.
