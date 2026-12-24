# The daemon can refuse sandboxed callers: useful on macOS, of little use on Linux

Date 2026-12-24. Topic: the ticket `2026-12-24-study-refusing-sandboxed-callers`. The question: can the
daemon refuse a caller that is inside an agent's sandbox, can a caller get around that, and what does it cost?

## Answer

- **macOS: yes.** The system tells the daemon whether the process at the other end is sandboxed. No trial
  got past the check. It needs one function that Apple does not document.
- **Linux: it can be told, but it closes little.** A caller that can reach qrun's socket can as a rule reach
  systemd's as well, and `systemd-run --user` runs any command outside the sandbox. That was tried, and it
  works without qrun.
- **pueue needs no change**, but qrun would have to replace pueue's start of the daemon (`pueue::daemon::run`)
  with its own: about 90 lines in the prototype, and more with tests and the config setting.
- A user who let the command `qrun` out of the sandbox would notice nothing. One who opened the socket instead
  would be refused until the config allows it.

The question to the human, with a recommendation:
`tickets/needs-input/2026-12-24-refuse-sandboxed-callers-or-not.md`.

## How this was found

- macOS 27.2: small C programs and a throwaway copy of qrun (commit `473f4a9`) whose daemon had the check,
  against callers under `sandbox-exec`. Each daemon had a `QRUN_HOME` of its own.
- Linux 7.2 (Ubuntu 24.04 in OrbStack): the same copy, without its SIGTERM handling, against callers in
  namespaces made with `unshare`. `bwrap` is not installed there.
- Source: pueue 4.0.5, [Codex](https://github.com/openai/codex) on 2026-12-24,
  [XNU](https://github.com/apple-oss-distributions/xnu/blob/main/bsd/kern/uipc_usrreq.c), Linux 6.4 and 6.5.
- **Not run**: the harnesses themselves. Their sandboxes were imitated. The macOS profile was written by hand:
  deny by default, all reads, all sockets, writes to one folder, which is close to Codex with network access on.

## Can the daemon tell?

**macOS.** `getsockopt(LOCAL_PEERTOKEN)` names the caller's process, and `sandbox_check_by_audit_token` says
whether it is sandboxed. It takes about 5 microseconds.

| Caller | Reported as sandboxed |
|---|---|
| plain | no |
| `(allow default)` and nothing else | yes |
| `(allow default)`, no writes to the home folder | yes |
| deny by default | yes |

- Claude Code, Codex and Cursor all use Seatbelt on macOS
  ([earlier finding](2026-12-24-agent-sandboxes.md),
  [Cursor](https://docs.grok.com/build/agents-window/agent/security/run-modes)), so all three would be seen. Sure
  of the mechanism; not tried with the harnesses.
- The function is private. [WebKit](https://webkit.googlesource.com/WebKit/+/14c083a2defb41fd1e10502cb0358551801bf4b9/Source/WebKit/Shared/Cocoa/SandboxUtilities.mm)
  uses it for the same question, but an Apple engineer
  [advises others against such calls](https://developer.apple.com/forums/thread/759312). qrun would have to look
  it up at run time and decide what to do when it is gone.

**Linux.** `SO_PEERCRED` gives the caller's process id. `/proc/PID/ns` and `/proc/PID/status` can then be
compared with the daemon's own:

| Caller | What differs from the daemon |
|---|---|
| plain, or a systemd user unit | nothing |
| own user, mount and PID namespace, as `bwrap` makes them | those namespaces |
| a seccomp filter | `NoNewPrivs`, `Seccomp` |
| Landlock alone | `NoNewPrivs` only; nothing says "Landlock" |
| a systemd user unit with `PrivateTmp` and `NoNewPrivileges` | user and mount namespace, `NoNewPrivs` |

- Codex always starts `bwrap` with a user namespace of its own (`bwrap.rs`), also with network access on, when it
  installs no network filter (`seccomp.rs`). Claude Code uses `bwrap` too. Cursor says that it makes a user namespace.
  All three would be seen: read, not run.
- There is no single answer to "is it sandboxed" on Linux. The check means "is it set up differently from the
  daemon", and that is why it makes more mistakes than on macOS.

**Refused by mistake:**

- macOS: anything that runs under Seatbelt for another reason, such as a build step that Homebrew or
  SwiftPM runs in its own sandbox (not tried), and a terminal inside a sandboxed app (not tried). On this Mac 392 of 553 of the user's processes
  are sandboxed, but they are parts of the system and apps; no terminal, shell or agent is among them.
- Linux: a container that has the socket mounted, a terminal from a Flatpak or Snap, a hardened systemd unit, and
  anything that sets `NoNewPrivs`. The unit and `setpriv --no-new-privs` were tried; the others follow from how they work.
- Both: a caller that ends before the answer. qrun itself always waits for it.
- Not refused: a job of qrun that calls qrun. Tried on both.

## Can a caller get around it?

Tried with a throwaway client that speaks to the socket without `qrun` and asks for a job that writes where the
caller may not:

| Caller | Daemon of today, macOS | With the check, macOS | With the check, Linux |
|---|---|---|---|
| sandboxed, waits for the answer | job ran | refused | refused |
| sandboxed, ends at once | job ran | no job in 41 tries | no job in 41 tries |
| sandboxed, hands the connection to a child and ends | job ran | refused | refused |
| not sandboxed, waits | job ran | job ran | job ran |

Two details made this hold:

- The check comes **after** the request was read, and a caller that is gone counts as sandboxed.
- On macOS the system names the process that used the socket last, not the one that connected. A process id can
  in theory be given to a new process between the two steps. On Linux 6.5 and later `SO_PEERPIDFD` closes that; on macOS
  the time is some microseconds. Not tried, and not a practical way in.

**A daemon of its own:**

- macOS: no. launchd refuses to load a job for a sandboxed caller, and `qrun` says so (exit 2). `qrun daemon`
  started directly could not open its socket under this profile; where it can, its jobs are in the same sandbox.
  From the sandbox `launchctl kickstart -k` can restart qrun's daemon, which ends a running job, but it starts
  the same program. `launchctl debug`, which could swap the program, wants root.
- Linux: **yes, and without qrun.** From inside new user, mount and PID namespaces, with the home folder and
  `/run/user` read-only, `systemd-run --user` started a command outside all of them. Whoever can open Unix sockets
  has this, unless the sandbox hides `/run/user`. Codex can bind the whole file system read-only (`bwrap.rs`), which
  leaves it visible. Without a systemd user manager this way is closed.

The check does not help either against a job that runs a file the agent may write, such as a `Makefile`, or against
other daemons that run commands, such as Docker's.

## Where the check goes

pueue accepts connections in `accept_incoming`, which takes no hook. Three places were looked at:

1. **An accept loop of qrun's own (built and tried).** pueue exports what is needed: `handle_request`,
   `task_handler::run`, `InternalState::restore_state`. The handshake, the pid file and the handling of SIGTERM are
   private and have to be written again. The prototype has 90 lines for both systems, with `run`, nested `run`,
   `status`, SIGTERM and a restart working on macOS. It left out: SIGINT, the clean-up after a panic, the
   config, and tests. Estimate for the real thing: 150 to 200 lines and the tests.
2. **A gate in front of pueue's own socket (not built).** The second socket would be reachable too, so its secret would
   have to be kept from the file system. More parts, and every byte is copied twice.
3. **In the command `qrun` only.** No protection: a caller can speak to the socket directly.

The cost of the first is not the lines but where they are. Start, restoring the queue and the clean end are where
a job can be lost, and each new pueue version would have to be compared with the copy.

## What a user would see

- `qrun` let out of the sandbox (`excludedCommands`, a Codex rule, Cursor's allowlist): nothing. It is then an
  ordinary caller.
- The socket opened to the sandbox instead, or Codex with network access on: every command, `status` included, ends
  with one line. In the prototype: `qrun: the daemon refuses callers inside a sandbox (see allow_sandboxed)`, exit 125.
  The real one should be exit 2 and name the way out.
- The config would get one setting, `allow_sandboxed = true` in `~/.config/qrun/config.toml`. The daemon has to
  read it from there itself, never from the caller, whose `QRUN_CONFIG` can point anywhere. A sandbox that lets the agent
  write to that folder undoes the check.

## Uncertain

- All three harnesses: their real sandboxes were not used.
- Whether `sandbox_check_by_audit_token` stays as it is in later versions of macOS.
- How often `/run/user` is hidden from an agent on Linux.
