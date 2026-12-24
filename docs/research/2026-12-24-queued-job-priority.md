# Queued jobs get far less CPU than a shell on macOS, because of how the daemon is launched

Date 2026-12-24. The human passed on an agent's report: "Queued jobs get about a
twelfth of the CPU an ordinary shell does under load, since they run at reduced macOS
priority." The question: is this a fault in pueue that cannot be got around? If it
were, qrun would need its own scheduler.

## Answer

The effect is real. It does not come from pueue, and there is a way round it: launch
the daemon so that macOS does not throttle it.

## Measured

Apple M2 Pro, 10 cores, load average about 110 from other work, pueue 4.0.5. Private
pueue daemons that differed only in how they were launched. Each row is one
single-threaded busy loop; all four ran at the same moment for 8 s of wall time, three
rounds. Priority is `ps -o pri=` of the job.

| Job started by | Priority | CPU seconds received |
|---|---|---|
| an ordinary shell, no queue | 31 | 3.56, 3.46, 3.53 |
| a daemon started from a shell (`pueued -d`) | 31 | 3.56, 3.50, 3.44 |
| a daemon under launchd with `ProcessType` `Interactive` | 31 | 7.91, 7.87, 7.86 |
| a daemon under launchd with no `ProcessType` | 20 | 0.47, 0.47, 0.27 |

The last row is what `brew services start pueue` sets up, and what the README tells
people to run. Its jobs got 7 to 13 times less CPU than the shell.

## Why

`man launchd.plist`, `ProcessType`: a job that does not set the key has its CPU and
I/O throttled by the system; `Interactive` jobs have no such limits. Every process the
daemon starts inherits this. Homebrew's pueue formula does not set the key, though
Homebrew supports it (`process_type`) and other formulae use it.

## What does not work

- From inside a job: under a throttled daemon, `taskpolicy -a` and
  `taskpolicy -t 0 -l 0` leave the job at priority 20. qrun cannot fix this per job.
- Editing the plist Homebrew wrote: `brew services start` writes it anew from the
  formula.

## What works

1. A LaunchAgent of our own for `pueued` with `ProcessType` `Interactive`, in place of
   the Homebrew service. It starts at login.
2. `pueued -d` from an ordinary shell. Jobs then get what a shell gets. It is not
   started again after a reboot, and it takes on any limits of the shell that starts
   it, so starting it from inside an agent's sandbox is a trap.
3. For every Homebrew user: `process_type :interactive` in Homebrew's pueue formula.
   That is a public pull request, so it is the human's call.

## Would a scheduler of our own avoid it?

Not by itself. A daemon of ours launched the same way would be throttled the same way.
A design without a daemon, where each `qrun run` waits for a lock and runs the job as
its own child, would get the shell's priority. But `submit`, and a job that survives a
killed `run`, need something that outlives the caller.

## Can qrun carry the daemon itself?

Read from the source of pueue 4.0.5, not built:

- The crate `pueue` is a library as well as two binaries. `pueue::daemon::run(config,
  profile, test)` is public; `pueued` is a thin wrapper around it. Its comment says it
  is exported so that the daemon can be tested, so no stability is promised.
- The crate `pueue-lib` has a typed client in an async and a blocking form
  (`BlockingClient`, `Request`, `Response`), and the settings type.
- Licence MIT OR Apache-2.0. Needs Rust 1.88 and tokio. `pueued` is a 6.2 MB binary.

## The state of pueue

[Nukesor/pueue#669](https://github.com/Nukesor/pueue/issues/669) (2026-05-08): the
author considers pueue finished and is looking for a maintainer. Bug fixes, dependency
updates and releases go on; new features and reviews of contributions do not. The last
release is 4.0.5, 2026-11-18. A risk to watch, not a reason to leave now.

## Uncertain

- The ratio depends on the load. Without contention the difference should mostly
  vanish; that was not measured.
- Why the `Interactive` daemon's job got more than a shell at the same priority.
- I/O throttling was not measured. Linux was not tested.
