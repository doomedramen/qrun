# Agent sandboxes block qrun's socket and launchd, so qrun has to be let out of them

Date 2026-12-24. Topic: "qrun inside agent sandboxes". The questions: what do the
sandboxes of Claude Code, Codex and Cursor allow, what must a user allow for qrun to work
there, what does that expose, and does [`daemon.md`](../features/daemon.md) hold up?

## Answer

- By default none of what qrun needs is allowed in Claude Code's or Codex's sandbox:
  not the socket, not starting a launchd job, not writing qrun's lock file and logs.
- The way to use qrun there is to run the command `qrun` itself outside the sandbox. All
  three harnesses have a setting for that. Opening only the socket exposes the same and
  works less well.
- `daemon.md` holds up in its main point (never start the daemon inside a sandbox). Four
  things in it, or in the tickets that build it, need care: see "What it means".

## How this was found

- Docs and source, read on 2026-12-24. Source commits:
  [sandbox-runtime](https://github.com/anthropic-experimental/sandbox-runtime)
  `47408b1` (what Claude Code uses) and [Codex](https://github.com/openai/codex)
  `c38deaa`.
- Runs on macOS 27.2.1 with `sandbox-exec` and profiles written for this test:
  - `claude`: rebuilt by hand from `src/sandbox/macos-sandbox-utils.ts`, deny by
    default, the same Mach services, all reads, writes to one folder.
  - `codex`: Codex's own `seatbelt_base_policy.sbpl`, all reads, writes to one folder.
  - `codex + network`: the same, plus the rules `seatbelt.rs` adds when network access is on.
  - `lenient`: `(allow default)` and one `(deny file-write* ...)`.
- **Not run**: the harnesses themselves, and anything on Linux. Linux statements below
  come from docs and source. Cursor does not publish its macOS profile.

## What the sandboxes do

| | Claude Code | Codex | Cursor |
|---|---|---|---|
| On by default | no ([docs](https://code.claude.com/docs/en/sandboxing)) | not checked | depends on the run mode; Auto-review uses it for shell commands ([docs](https://docs.grok.com/build/agents-window/agent/security/run-modes)) |
| Mechanism | macOS Seatbelt; Linux bubblewrap and seccomp | the same | macOS Seatbelt; Linux Landlock and seccomp |
| Unix socket, macOS | blocked, except paths in `allowUnixSockets` | blocked with network off; **all allowed** with network on | not documented |
| Unix socket, Linux | `socket(AF_UNIX)` blocked; only `allowAllUnixSockets` opens it, for every socket | network off: `connect` and `bind` blocked; network on: allowed (`seccomp.rs`) | not documented |
| Writes | the working folder and a temporary folder | the workspace and temporary folders | the workspace and temporary folders |
| PID namespace, Linux | yes, `--unshare-pid --die-with-parent` | yes by default, the same flags | not documented |
| Marker in the environment | `SANDBOX_RUNTIME=1` | `CODEX_SANDBOX` (`seatbelt` on macOS), `CODEX_SANDBOX_NETWORK_DISABLED=1` | `CURSOR_SANDBOX` |

`cursor.com/docs` now redirects to `docs.grok.com`, where the product is called Grok
Build. The file names are still `.cursor/`.

## Measured on macOS

**Starting a launchd job.** A throwaway job, `launchctl bootstrap gui/<uid>`:

| Caller | Result |
|---|---|
| no sandbox | exit 0, job runs at priority 31 |
| `claude`, `codex`, `codex + network`, `lenient` | exit 5, `Bootstrap failed: 5: Input/output error` |
| `claude` with every Mach service allowed | the same |
| `(allow default)` and nothing else | the same |
| `lenient` with `(allow job-creation)` added | exit 0, priority 31 |

So launchd refuses every sandboxed caller unless its profile names `job-creation`. The
log of launchd says "Caller not allowed to perform action". The exit code 5 is not
specific to a sandbox. `launchctl load` printed its failure and still exited 0.

**Restarting a job that launchd already holds.** `launchctl kickstart gui/<uid>/<label>`
worked from `claude`, `codex` and `codex + network` (the job's run count went 0, 1, 2, 3).
The job wrote to a folder those profiles forbid, at priority 31: it runs outside the
sandbox. `launchctl bootout` from `claude` worked too, so a sandboxed command can also stop it.

**Connecting to a socket.** The error tells the cases apart, as long as the socket file
exists:

| Socket | No sandbox | `claude`, `codex` | socket allowed |
|---|---|---|---|
| a daemon listens | connected | `EPERM` | connected |
| file left by a dead daemon | `ECONNREFUSED` | `EPERM` | `ECONNREFUSED` |
| no file | `ENOENT` | `ENOENT` | `ENOENT` |

**qrun as built today**, against a private pueue daemon that was running:

| Profile | `qrun run` | `qrun status` |
|---|---|---|
| `claude`, `codex` | "daemon is not running; fix: brew services start pueue", exit 2 | the same |
| `claude`, socket allowed | "cannot write .../lock: Operation not permitted", exit 125 | works |
| `codex + network` | the same, exit 125 | works |
| `claude`, socket and qrun's folder allowed | works; the job runs outside the sandbox | works |

The first row is wrong: the daemon was running. The user would start it, and get the
same message again.

**A way out nobody opened.** From `codex + network`, `pueue add` against the private daemon
queued a job that wrote to a folder the profile forbids. Reads are allowed, so the
daemon's secret can be read, and the socket is reachable. Mode 0700 does not help: the
agent is the same user. The same holds for any daemon that runs commands, such as
Docker's or a plain pueue.

## What a user has to allow

Run `qrun` outside the sandbox:

- **Claude Code**, macOS and Linux, in `~/.claude/settings.json`:
  `{"sandbox": {"excludedCommands": ["qrun *"]}}`. The normal permission rules still
  apply. A call stays sandboxed if it has a `cd`, a redirection other than `2>&1`, a
  subshell, `$(...)`, or a full path to the program, or if it is chained with a command
  that is not excluded ([docs](https://code.claude.com/docs/en/settings-reference#sandbox-excludedcommands)).
- **Codex**, in `~/.codex/rules/default.rules`:
  `prefix_rule(pattern = ["qrun"], decision = "allow")`. `allow` runs it outside the
  sandbox without asking, `prompt` asks first. A call with a redirection, a variable or
  a wildcard is judged as one `bash -lc` script, so the rule does not match it
  ([docs](https://developers.openai.com/codex/rules)).
- **Cursor**: `qrun` in the terminal allowlist. Allowlisted commands run outside the
  sandbox. `terminalAllowlist` in `~/.cursor/permissions.json` replaces the list in the
  app, it does not add to it
  ([docs](https://docs.grok.com/build/agents-window/reference/permissions)).

Opening the socket instead (`allowUnixSockets` in Claude Code,
`[permissions.<name>.network.unix_sockets]` in Codex) is the worse choice:

- qrun's folder must be made writable as well.
- On Linux, Claude Code can only open all sockets at once, Docker's included.
- Every sandboxed program can then queue jobs, without a permission check on `qrun`.
- The job gets the sandbox's environment (its proxy settings and markers) while it runs
  outside it. This follows from `daemon.md`, "Jobs"; it was not run.

**What it exposes**: `qrun run -- ANYTHING` runs anything, with the user's full access.
Allowing `qrun` without a prompt is the same as allowing every command without a prompt.

## What it means for qrun

1. **A blocked socket is not a missing daemon.** After `EPERM`, qrun must not try to start
   a daemon and must not say "run `qrun status` once in a terminal": that does not help
   while the socket is blocked. Ticket `2026-12-24-say-when-a-sandbox-blocks-qrun.md`.
2. **On Linux the fallback can lose jobs.** `daemon.md` starts a plain detached process
   when no systemd user manager answers. Inside bubblewrap's PID namespace that process, and
   every job in it, is killed when the agent's command ends. By default it cannot get that
   far, because the folder is not writable. With the folder or `QRUN_HOME` opened, it can.
   Ticket `2026-12-24-linux-no-daemon-inside-a-sandbox.md`.
3. **The launch ticket's sandbox test** (`2026-12-24-daemon-reduced-priority.md`) needs
   `(allow job-creation)` in its profile, or launchd refuses. Noted in its log, with the
   use of `kickstart`.
4. **The README** must give the settings above, say what they expose, and say that Codex
   with network access on can reach the daemon with no setting at all. Agents should use
   `qrun run -C DIR`, never `cd DIR && qrun run`, and no redirections. Noted in the same log.

## Uncertain

- The `claude` profile is a reconstruction; Claude Code may add rules of its own.
- Whether Cursor's sandbox blocks Unix sockets or launchd.
- All of Linux: nothing was run there. Whether `systemd-run --user` is reachable depends on
  the same socket rules, because it talks to systemd over a Unix socket.
- macOS versions other than 27.2.1.
