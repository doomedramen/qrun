# On Linux, systemd ends nothing but the daemon, and a detached daemon takes back its soft limits

| Field | Value |
|---|---|
| Date | 2026-12-24 |
| Made by | agent |
| Ticket | 2026-12-24-suite-passes-on-linux.md |
| Status | to review |

## Decision

- The daemon's systemd unit has `KillMode=process`: when the daemon ends, systemd ends no other
  process of the unit. The daemon ends its jobs itself on SIGTERM, and after a crash the next daemon
  does it, as on macOS.
- The unit has `OOMPolicy=continue`: when the kernel ends a process of a job because memory is short,
  systemd leaves the daemon alone.
- A detached daemon raises its soft limits to the hard ones for CPU time, file size, data, address
  space, resident memory, processes and locked memory. It keeps those on open files, stack and core
  files as the command had them.

## Why

- [Daemon](../features/daemon.md), "What a job leaves running": what a job has detached with `setsid`
  outlives it. With systemd's default (`control-group`) it was killed when the daemon ended, which since
  [the daemon ends when it is idle](2026-12-24-daemon-ends-itself-when-idle.md) is 10 minutes after the
  last job.
- With systemd's default for memory (`stop`), one job that uses too much ends the daemon and with it the
  jobs in all other groups. Priority 1 in [goals](../goals.md), correctness: no lost job.
- [Daemon](../features/daemon.md), "Starting": the daemon keeps no limits of the command that started
  it. A soft limit on CPU time would end the daemon itself after a while. Linux starts every system with
  the soft limit equal to the hard one, except for open files, stack and core files. For open files see
  [launch details](2026-12-24-launch-details.md).

## Alternatives considered

- Say in the docs that Linux differs, and leave systemd to end everything: the same script would then
  behave differently on the two systems, and the crash protection of qrun would be tested on one only.
- Raise the limit on the stack too: "unlimited" there changes how Linux lays out memory for each program.

## Consequences

- systemd 243 (2019) or newer is needed where a user manager answers.
- After a crash with nobody using qrun, the job of the dead daemon runs on until the next command, as on
  macOS. Before this, systemd ended it at once.
- Overturns the last sentence on Linux in "Consequences" of
  [the decision on a dead daemon's jobs](2026-12-24-end-jobs-of-a-dead-daemon.md).
- Updated: [daemon](../features/daemon.md).
