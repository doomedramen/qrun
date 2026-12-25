---
title: On Linux, keep the daemon alive after the sandbox or the login that started it
status: done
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
- 2026-12-25 (implementer, after the review). Reasons to address:
  1. False alarm: with a whole session in one `bwrap --unshare-pid --die-with-parent`, every command ended with exit 2.
     The record is wrong that a systemd user manager helps: it does not answer in a new PID namespace.
  2. Where no daemon is started, `log` and `wait` of a collected job ended with exit 2, although their result is saved.
     Decide what `status` says.
  3. `submit` still says "queued" and loses the job in Codex with its own `/proc` and `cd /; qrun submit`, `2>&1`, a pipe or
     `timeout`. Only the decision record said so.
- 2026-12-25 (implementer): what was done about them.
  1. Seen with bubblewrap 0.9.0 in a container: the kernel is to kill (`PR_GET_PDEATHSIG` 9) the one command that bubblewrap
     runs, and nothing that this command starts, also not what is left behind and gets bubblewrap as its parent.
     So `sandbox::fate` has three answers. qrun is that command: no daemon, exit 2. A deadly `bwrap` is further up:
     the daemon is started, with one line on stderr. Neither: as before. So the second criterion now holds where it is
     certain; behind a shell, as in Claude Code, the last sentence of the third one applies.
  2. `wait` and `log` answer from the saved files whenever no daemon can be asked, on macOS too. Not for a task that is saved
     as cancelled: it may still be in the queue. `status` stays with exit 2: only the daemon knows the queue.
  3. In `docs/features/daemon.md` and the README. The decision record is corrected; it had not landed yet.
- 2026-12-25 (implementer): tried with the new build and bubblewrap 0.9.0, as a normal user in a throwaway container without
  systemd (Ubuntu 24.04). `[c]` is `bwrap --bind / / --dev /dev --unshare-pid --die-with-parent --proc /proc --`.
  - `[c] bash -c "qrun run -- echo hi; qrun submit -- echo there; qrun wait 1"`: exit 0, both results, the line once.
  - Then, with no daemon: `[c] qrun log 0 --print`, `[c] qrun log 0` and `[c] qrun wait 0` print the saved result, exit 0.
  - `[c] qrun status`, `[c] qrun submit -- true`, the same with `--as-pid-1` and as `bash -c 'qrun submit -- true'`: the line of
    the sandbox, exit 2, no daemon.
  - `[c] bash -c "eval 'qrun submit -- sleep 3' && pwd -P"`, as Claude Code does it, `[c] timeout 5 qrun submit ...`, and
    `--as-pid-1` with the outer `/proc` and `bash -c 'cd /; qrun submit ...; true'`: the id, and the line on stderr.
  - `--as-pid-1` with its own `/proc` and `cd /;`, `timeout`, `2>&1` or a pipe: the id and no line, as the docs now say.
  - No false alarm: `docker run IMAGE qrun run -- echo hi`, with and without `--init`, and `sh -c 'qrun submit ...; qrun wait 0'`.
  - In `qrun-linux`, whose user manager answers: `unshare -r --pid --fork systemctl --user show --property=Version` exits 1.
- 2026-12-25 (implementer): checks after the review, rebased onto `main` (`3c2d07d`).
  - `scripts/q run -g heavy -- cargo test` on the Mac (task 408): 86 unit, 157 integration and 4 other tests pass.
  - `cargo test` in `qrun-linux` through the same queue, with a user manager (task 409) and with both variables unset (task
    414): each 84 unit, 151 integration and 4 other tests pass. New there: `linux::a_collected_job_needs_no_daemon` and
    `linux::a_session_in_a_sandbox_starts_a_daemon_and_says_that_it_ends_with_it`.
  - `cargo build`, `cargo clippy --all-targets -- -D warnings`: clean on both systems. `cargo fmt --check`: clean.
- 2026-12-25 (merger): merged. A detached daemon is not started where `qrun` is the one command of a `bwrap` that
  would kill it (exit 2); further down a sandbox it is started with one line; `wait` and `log` answer a collected job
  without a daemon; the docs say what a logout does. Review: approved with changes, the follow-up is
  `tickets/open/2026-12-25-submit-as-the-first-process-of-a-container.md`. Checks on the Mac after the rebase onto
  `main`: `cargo build`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check`, `cargo run -- status` and
  `scripts/q run -g heavy -- cargo test` (task 424), each exit 0.
