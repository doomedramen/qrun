# On Linux, qrun starts no detached daemon where it is certain that the sandbox would kill it

| Field | Value |
|---|---|
| Date | 2026-12-25 |
| Made by | agent |
| Ticket | 2026-12-24-linux-daemon-outlives-its-caller.md |
| Status | to review |

## Decision

Where qrun would start a detached daemon, it first looks for one of two signs. If it finds one, it starts nothing
and ends with one line, exit 2:

- A process above it is bubblewrap (`bwrap`), and its options, up to `--`, have `--die-with-parent` and
  `--unshare-pid` or `--unshare-all`. qrun reads this in `/proc`, from its parent up.
- qrun is process 1 itself, and the kernel is to kill it when its parent ends (`PR_GET_PDEATHSIG`).

In every other case it starts the daemon, as before. A daemon that runs is used in any case, and so is a systemd user
manager that answers: it starts the daemon outside the sandbox.

## Why

- Correctness, priority 1 in [goals](../goals.md): the kernel kills everything in a PID namespace together with its
  first process. Tried: `qrun submit` as the whole command of such a sandbox printed an id with exit 0, and a second
  later there was no daemon, and the job had been killed.
- A false alarm would keep qrun from working in containers, in CI and in WSL, where it works today. So the options
  of bubblewrap decide, and not its name: without `--die-with-parent` it waits for everything that still runs in
  there, and the daemon and the job went on.
- The processes above, and not only process 1: in a container a sandbox often cannot mount a `/proc` of its own.
  Claude Code (`enableWeakerNestedSandbox`) and Codex then keep the outer one, where process 1 is that of the container.
- The second sign is for Codex. It has bubblewrap run the command itself as process 1 (`--as-pid-1`), so bubblewrap is
  not to be seen in a `/proc` of the sandbox. Docker, with and without `--init`, sets no such signal.

## Alternatives considered

- The variables that the harnesses set: a job inherits them and runs outside the sandbox
  ([decision](2026-12-24-how-qrun-tells-a-sandbox.md)).
- Any PID namespace, any user namespace, or one that maps a single user: ordinary and rootless containers have them.
- Process 1 is named `bwrap`: also true of sandboxes that let the daemon live, and not seen in the two cases above.

## Consequences

- Not recognised, so the daemon is started and killed: Codex with a `/proc` of its own when qrun is not the
  whole command (`cd DIR && qrun run`), bubblewrap with its options in a file (`--args`), and sandboxes made without
  bubblewrap. All of them also need a writable qrun folder and no systemd user manager to get that far.
- Somebody who runs a whole agent session in one such bubblewrap gets the line too, although the daemon would live as
  long as the session. qrun cannot tell the two apart. There the daemon has to be started outside, with the same
  `QRUN_HOME`.
- Tried with bubblewrap 0.9.0 in a container, with the options that the sources of Claude Code's
  sandbox (`47408b1`) and of Codex (`c38deaa`) have. The harnesses themselves were not used. WSL was not used
  either, only a PID namespace whose first process is named `/init`.
- Updated: [daemon](../features/daemon.md), [architecture](../architecture.md).
