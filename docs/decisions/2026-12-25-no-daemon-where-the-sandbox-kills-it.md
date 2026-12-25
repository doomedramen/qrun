# On Linux, qrun starts no daemon where the sandbox is certain to kill it with the command, and warns where it may

| Field | Value |
|---|---|
| Date | 2026-12-25 |
| Made by | agent |
| Ticket | 2026-12-24-linux-daemon-outlives-its-caller.md |
| Status | to review |

## Decision

A bubblewrap (`bwrap`) with `--die-with-parent` and `--unshare-pid` or `--unshare-all` kills everything in it as soon as
the one command that it runs has ended. Where qrun would start a detached daemon, there are three cases:

- **Certain**: qrun is that command itself. No daemon is started: one line, exit 2. The sign: the kernel is to kill
  qrun when its parent ends (`PR_GET_PDEATHSIG` is SIGKILL), and its parent is such a `bwrap`, or qrun is process 1.
- **Likely**: such a `bwrap` is above qrun in `/proc`, but something else in there goes on, such as the shell of a whole
  session, or only the shell around this one command. The daemon is started, and the command that starts it prints
  one line on stderr: the daemon ends with the sandbox, and what to do if that is too early.
- **Neither**: the daemon is started, as before.

One more case is certain, in any container: `submit` is process 1 (added with the ticket
2026-12-25-submit-as-the-first-process-of-a-container.md). It starts no daemon: one line, exit 2, that says to use `qrun run`.
Every other command starts one there. Through a shell this holds only where the shell replaces itself with the command
(`bash -c` with a single one, `sh -c 'exec qrun submit ...'`).

A daemon that runs is used in every case. Where none runs and none is started:

- `wait` and `log` answer for a job that was collected from its saved files. This holds whatever the reason is that no
  daemon can be asked. A task that is saved as `cancelled` is left out.
- `status` ends with the line and exit 2, like every other command.

## Why

- Correctness, priority 1 in [goals](../goals.md): `qrun submit` as the whole command of such a sandbox printed an id with
  exit 0, and a second later there was no daemon, and the job had been killed.
- The ticket: when qrun cannot tell, it starts the daemon. A shell around one command and the shell of a session look the
  same, and in a session everything works. A line costs a session one line for each start of the daemon.
- bubblewrap sets the signal for the command that it runs, and a new process does not inherit it. So a process that a
  shell left behind, which also has `bwrap` as its parent, is not taken for the command.
- `run` is refused too, though its own job would end in time: other agents may queue into the same daemon, and it
  would take their jobs with it.
- The kernel kills everything in a PID namespace with its process 1, so for `submit` as process 1 the loss is certain. `run` as
  process 1 of an ordinary container is not refused: the container was made for this one command, and its job has ended when
  `run` does. For the same reason the line names `run`, and not a sandbox.
- The result of a collected job needs no daemon. A `cancelled` one may be untrue, if the daemon went away before
  the task was removed ([decision](2026-12-24-cancelled-result-of-lost-daemon.md)).
- Only the daemon knows what is queued. An empty table could be wrong, and an agent would start its job beside the
  others. A daemon started only for `status` would start the queued jobs that it finds, and they would be killed.
- The processes above qrun are looked at, and not only process 1: in a container a sandbox often cannot mount a `/proc`
  of its own. Claude Code (`enableWeakerNestedSandbox`) and Codex then keep the outer one.
- Codex has bubblewrap run the command itself as process 1 (`--as-pid-1`), so no `bwrap` is to be seen in a `/proc`
  of the sandbox. Docker, with and without `--init`, sets no such signal.

## Alternatives considered

- Refuse wherever such a `bwrap` is above qrun: a whole session in one sandbox, which works, would get exit 2 for every
  command.
- Say nothing in the likely case: `submit` would lose the job without a word.
- The variables that the harnesses set: a job inherits them and runs outside the sandbox
  ([decision](2026-12-24-how-qrun-tells-a-sandbox.md)).
- Any PID namespace, any user namespace, or one that maps a single user: ordinary and rootless containers have them.
- Process 1 is named `bwrap`: also true of sandboxes that let the daemon live, and not seen in the two cases above.

## Consequences

- Claude Code puts a shell around each command, so there qrun warns and does not refuse.
- Neither refused nor warned, so `submit` says "queued" and the job is lost: Codex with a `/proc` of its own when qrun is
  not the whole command (`cd DIR; qrun submit`, `2>&1`, a pipe, `timeout` before it), bubblewrap with its options in a
  file (`--args`), and sandboxes made without bubblewrap. They need a writable qrun folder to get that far.
- The same loss, and not recognised either: a `submit` below an init program that ends with it (`docker run --init IMAGE qrun
  submit`), which looks like any command below an init program. So does one below a shell that stays process 1 for this one
  command, as `sh` does on Debian and Ubuntu, where it is dash (`docker run IMAGE sh -c 'qrun submit ...'`): it looks like
  a shell that goes on. And a daemon that already runs in another sandbox or
  container and is used from here (tried with `unshare --pid`: `submit` prints an id, and the job is reported as killed once that
  sandbox has ended). From a sandbox beside it, the system does not tell such a daemon from one outside, and a container that
  goes on for months is an ordinary place for a daemon.
- `qrun daemon` as process 1 is only documented as wrong. qrun never starts it so.
- A systemd user manager does not help in any of these cases, also on a host that has one: it does not answer a process in
  another PID namespace (tried with systemd 255: `systemctl --user show` fails there). So qrun would start a
  detached daemon.
- Tried with bubblewrap 0.9.0 in a container, with the options that the sources of Claude Code's
  sandbox (`47408b1`) and of Codex (`c38deaa`) have. The harnesses themselves were not used. WSL was not used
  either, only a PID namespace whose first process is named `/init`.
- Updated: [daemon](../features/daemon.md), [log](../features/log.md), [status](../features/status.md),
  [submit and wait](../features/submit-wait.md), [architecture](../architecture.md), the README.
