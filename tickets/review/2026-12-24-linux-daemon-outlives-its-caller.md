---
title: On Linux, keep the daemon alive after the sandbox or the login that started it
status: review
milestone: 2. Hardened
priority: P1
area: daemon
created: 2026-12-24
raised-by: agent
owner: loop-implementer
branch: 2026-12-24-linux-daemon-outlives-its-caller
rejections: 1
blocked-by: 2026-12-24-suite-passes-on-linux.md
---

## Problem

Two things can end the daemon on Linux together with whoever started it, and with it the jobs of
other agents. That is a lost job (`docs/goals.md`, "Must never happen"). Both were read in the source or
follow from how systemd works; neither was run.

1. **A sandbox.** When no systemd user manager answers, the daemon starts as a detached process
   (`docs/features/daemon.md`, "How it is launched"). The Linux sandboxes of Claude Code and Codex run
   each command in a PID namespace of its own (`bwrap --unshare-pid --die-with-parent`). When the command
   ends, the kernel kills everything in it, detached or not. By default the sandbox stops qrun earlier,
   because its folder is not writable. The case needs a writable folder, or a `QRUN_HOME` inside the
   project, and Unix sockets allowed. On macOS the doc already forbids this fallback.
2. **A logout.** With systemd the daemon is a unit of the user manager, which systemd ends soon after
   the user's last session closes. Somebody who runs `qrun submit` over SSH and disconnects would lose
   the running job. `loginctl enable-linger` prevents it.

## Acceptance criteria

- [x] First, shown on Linux: `qrun submit` as the whole command of a `bwrap --unshare-pid
      --die-with-parent` with a writable `QRUN_HOME` and no systemd. The log says what happened to the
      daemon and the job. If they survive, the next two criteria fall away.
- [x] Otherwise qrun does not start a detached daemon there: one line that says it is inside a sandbox
      and has to be allowed to run outside it, exit 2. A daemon that already runs outside is used.
- [x] How qrun tells such a sandbox from an ordinary container, where the detached daemon must still
      start, is written in `docs/features/daemon.md` and is unit-tested. When it cannot tell, it starts
      the daemon, as today.
- [x] Shown on Linux with systemd: what happens to a running job after the last logout, with and without
      lingering.
- [x] `docs/features/daemon.md` ("Starting") says what a logout does on Linux, as it does for macOS. The
      README says it for both, and names `loginctl enable-linger` if it is needed. Today it says only that
      the daemon "keeps running in the background".
- [x] `docs/features/daemon.md` and the README's Linux part say that qrun needs systemd 243 or newer when it
      uses systemd. Today only `docs/decisions/2026-12-24-systemd-unit-leaves-processes-alone.md` does.
- [x] `.loop/local.md` says how to try qrun on Linux without a user manager: unset both `XDG_RUNTIME_DIR` and
      `DBUS_SESSION_BUS_ADDRESS`. With only the first pointed to nothing, systemd can still answer.
- [x] About macOS, because this ticket edits the same section: these sentences are in the docs, word for word
      (`docs/research/2026-12-24-macos-protected-folders.md`; nothing to try, and not to be tried on this Mac).
      - `docs/features/daemon.md`, a new item at the end of the list in "Starting":
        "On macOS the system asks the user before a program reads in Documents, Desktop, Downloads or iCloud
        Drive, or on a removable or network volume. For a job, `qrun` counts as that program, not the terminal
        or the app that the command came from. So a job can fail there, or wait for the user's answer and hold up
        its group, although the same command works in the shell.
        ([Finding](../research/2026-12-24-macos-protected-folders.md).)"
      - README, a paragraph of its own after the one that begins "The daemon keeps running in the background":
        "On macOS, a job that reads in Documents, Desktop, Downloads or iCloud Drive, or on a removable or
        network volume, needs a permission for `qrun` itself; that of your terminal does not count. If macOS
        asks about `qrun`, the job waits for your answer. If a job fails with `Operation not permitted`,
        allow `qrun` in System Settings, Privacy & Security, under Files & Folders, or under Full Disk Access
        if it is not listed there. Every job of qrun can then read there. macOS may ask again after an upgrade.
        A project in another folder needs none of this."

## Notes

- `docs/research/2026-12-24-agent-sandboxes.md`.
- Candidates for telling them apart: the name of process 1 (`/proc/1/comm`, `bwrap` in such a namespace);
  the variables `SANDBOX_RUNTIME`, `CODEX_SANDBOX`, `CODEX_SANDBOX_NETWORK_DISABLED`, `CURSOR_SANDBOX`.
- Newer Ubuntu versions may forbid `bwrap` to a normal user by an AppArmor setting. Not checked.
- `2026-12-24-say-when-a-sandbox-blocks-qrun.md` has the line for a blocked socket. Use the same words.

## Log

- 2026-12-24: filed from the research turn on agent sandboxes, as
  `2026-12-24-linux-no-daemon-inside-a-sandbox.md`.
- 2026-12-24: plan of milestone 2: joined with `2026-12-24-linux-logout-ends-the-daemon.md`, since both
  need the same Linux set-up and change the same section of the docs. The container case moved to
  `2026-12-24-suite-passes-on-linux.md`.
- 2026-12-24: the last two criteria added from the review of `2026-12-24-suite-passes-on-linux.md`.
- 2026-12-24 (research turn): the criterion about macOS added, from the closed ticket
  `2026-12-24-macos-protected-folders.md`.
- 2026-12-25 (implementer): the problem first, with `qrun` built from `main`, as a normal user in a throwaway container
  (Ubuntu 24.04, bubblewrap 0.9.0, no systemd):
  - `bwrap --bind / / --dev /dev --proc /proc --unshare-pid --die-with-parent qrun submit -- sh -c 'echo start...; sleep 4;
    echo end...'` with a writable `QRUN_HOME`: prints the id, exit 0. One second later no daemon runs. The job wrote
    `start` and never `end`. So the daemon and the job are lost.
  - The same without `--die-with-parent`: the daemon lives on, because bubblewrap waits for it. The same without
    `--unshare-pid`: it lives on too. So the options decide, not the name.
  - Read in the sources: Codex (`c38deaa`, `launcher.rs`) adds `--as-pid-1`, so no `bwrap` is to be seen in `/proc`
    there. Claude Code's `enableWeakerNestedSandbox` and Codex without a `/proc` mount keep the outer `/proc`. The name of
    process 1, as in the notes, would have missed both.
- 2026-12-25 (implementer): `sandbox::kills_what_is_left` and `Way::Nowhere` in `src/launch.rs`. Decision:
  `docs/decisions/2026-12-25-no-daemon-where-the-sandbox-kills-it.md`. Tried with the new build in the same container:
  - Exit 2, `qrun: the daemon is not available: a sandbox blocks qrun: a daemon started here would be killed when this
    command ends, and its jobs with it; do not run the job without qrun; qrun has to be allowed ...`, for the options of
    Claude Code, the same with `--bind /proc /proc`, and those of Codex with and without a `/proc` of its own.
  - Not recognised, as the decision says: Codex with its own `/proc` and `bash -lc 'cd /; qrun submit ...'`.
  - With a daemon started outside, the same sandbox queued into it, and the job wrote `start` and `end`.
  - No false alarm: `docker run IMAGE qrun run -- echo hi`, with and without `--init`; `docker run IMAGE sh -c`; a container
    with `tail -f /dev/null` as its first process and two `docker exec`; a PID namespace with `/init` as its first
    process, as in WSL (WSL itself was not at hand); two logins over SSH. The daemon started in all of them.
- 2026-12-25 (implementer): logout, in `qrun-linux` (systemd 255, `KillUserProcesses` and `UserStopDelaySec` at
  their defaults), with a throwaway user, removed since, logged in through PAM (`systemd-run -p PAMName=login -p User=...`,
  not sshd). The job was `sleep 22` between two marks, and the login ended one second after `submit`.
  - Without lingering: 1 s later the user is `closing` and the daemon runs; 14 s later the user and the daemon are gone.
    The job never wrote its second mark. At the next login `qrun wait 0`: `task 0 killed (exit 137), ... ran 11s`.
  - With `loginctl enable-linger`: the daemon ran on, and `qrun wait 1` said `task 1 ok (exit 0), ... ran 22s`.
- 2026-12-25 (implementer): the macOS sentences are in as written here, apart from line breaks. Nothing was tried on them.
- 2026-12-25 (implementer): checks.
  - `scripts/q run -g heavy -- cargo test` on the Mac (task 383): 85 unit, 155 integration and 4 other tests pass.
  - The same in `qrun-linux`: with a user manager (task 387) and with both variables unset (task 391), each 83 unit, 148
    integration and 4 other tests pass. New there: `linux::no_daemon_is_started_in_a_sandbox_that_would_kill_it`, with a
    process that has the name and the options of `bwrap`.
  - `cargo build`, `cargo clippy --all-targets -- -D warnings && cargo fmt --check`: clean on both systems.
