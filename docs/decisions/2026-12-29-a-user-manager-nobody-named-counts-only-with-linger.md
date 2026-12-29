# A user manager that the caller does not name is used only if the user has lingering enabled

| Field | Value |
|---|---|
| Date | 2026-12-29 |
| Made by | agent |
| Ticket | 2026-12-29-daemon-of-a-system-service-dies-with-it.md |
| Status | to review |

## Decision

On Linux, where `systemctl --user` does not answer and `XDG_RUNTIME_DIR` is not set, as in a system service with `User=`, in cron
and under `sudo -u`:

- qrun starts the daemon through the user manager in `/run/user/UID` if that folder belongs to the user, `loginctl` says that
  the user has lingering enabled, the manager is in the same mount namespace as the command, no bubblewrap that kills what it leaves is above the command, and the command is not process 1.
- Otherwise the daemon is a detached process, as before, also while the user is logged in and a user manager runs.
- If such a detached daemon is in a system service that kills its processes when it ends (`KillMode` is `control-group` or
  `mixed`), the command that started it prints one line that names the service and the cure, `sudo loginctl enable-linger UID`. Without
  `sudo` systemd refused it in the trials, in a service and in a login.
- A service with a mount namespace of its own (`PrivateTmp=yes` and the like) keeps its daemon, also with lingering, and also if
  qrun cannot tell. There the line names what works: `XDG_RUNTIME_DIR=/run/user/UID` in the service, together with
  lingering, if no job needs the files that only the service has.
- All questions to systemd before a start together get 10 seconds.

## Why

- Correctness, priority 1 in [goals](../goals.md): no job that is safe today may be lost. A daemon that cron starts today outlives a
  logout, because `cron.service` leaves its processes alone. Without lingering, the user manager ends about 10 seconds after
  the user's last session, and would take that daemon and its jobs with it. With lingering it goes on until the machine shuts down.
- With lingering the user manager is at least as safe as every place that a detached daemon can be in.
- A job from a service with a `/tmp` of its own ran before this decision. Under the user manager it cannot start (exit 125), because
  its folder does not exist there. Where somebody sets the variable, that is their choice.
- The two namespaces are compared by the number of the mount at `/` in `/proc/PID/mountinfo`. The links `/proc/PID/ns/mnt`
  look simpler, but an ordinary user (UID 1000) may not read that of the own user manager, which has the capability `CAP_WAKE_ALARM`
  (tried with systemd 255). A user below 1000 may, which hides the fault in a trial.
- Inside a sandbox the variable may be missing on purpose, and the daemon would run outside the sandbox. What qrun does there
  is [decided](2026-12-25-no-daemon-where-the-sandbox-kills-it.md), and stays.
- The line follows the same decision: where the daemon may be killed too early, it is started, and the command says so once.

## Alternatives considered

- Use the user manager whenever it runs: a job from cron, or from a service that goes on for months, would die with a logout.
- Use it without lingering only in a service that kills its processes: whether the service or the user's last session ends first is
  not known. qrun would trade one loss for the other.
- Refuse to start the daemon in such a service: `run` works there today, and so does all else for as long as the service runs.
- Look for the file in `/var/lib/systemd/linger`: that is how systemd keeps it today, not an interface.
- Name `KillMode=process` for a service with files of its own: the daemon and its jobs do outlive the service, but the next run of the service
  has another `/tmp`, and its job ran in the folder of the first one without a word (tried).
- Enable lingering from qrun: it is a setting of the user's whole account.

## Consequences

- `XDG_RUNTIME_DIR` unset no longer means a detached daemon. Tests and trials that want one point the variable to nothing.
- A daemon in the user manager has the user's own groups, and none of the service's extra groups, limits or protections.
- A daemon that runs already is used as before, also if it sees other files than the caller. If the folder does not exist there, the job is
  reported as not started.
- A command that starts the daemon without the variable asks `loginctl` and `systemctl` once more. One in a system service may ask what
  the service does with its processes. Nothing is asked when a daemon runs already.
- Updated: [daemon](../features/daemon.md), [installing](../installing.md), `.loop/local.md`.
