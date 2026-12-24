# The built-in daemon

qrun runs jobs through a daemon of its own, which is pueue's daemon compiled into the
`qrun` binary. Nobody has to install, start or configure anything.
([Decision](../decisions/2026-12-24-built-in-daemon.md).)

Not yet built: until the tickets named in the decision land, qrun uses an installed
`pueue` and its default daemon.

## Starting

- Every command that needs the queue (`run`, `submit`, `wait`, `status`, `log`,
  `cancel`) starts the daemon if it is not running, waits until it answers, and goes
  on. Nothing is printed about it.
- There is one daemon for each `QRUN_HOME`. Commands started at the same moment end up
  with one daemon, never two.
- It keeps running until it is stopped or the machine shuts down. It is not a login
  item: after a restart of the machine the next command starts it.
- It is stopped with SIGTERM. Its process id is in `pueue.pid` in its directory.

## How it is launched

- macOS: by launchd, with `ProcessType` `Interactive`. A daemon launched without that
  is throttled, and so is every job in it: 7 to 13 times less CPU than a shell under
  load ([finding](../research/2026-12-24-queued-job-priority.md)). If launchd refuses,
  which is what happens inside some agent sandboxes, qrun does not fall back to a plain
  process: it prints one line that says to run `qrun status` once in a terminal, exit 2.
- Linux: as a transient systemd user unit when a systemd user manager answers.
  Otherwise, as in most containers, as a detached background process.

## Jobs

- A job runs in the directory and with the environment of the `run` or `submit` that
  queued it, never with those of the command that happened to start the daemon.
- On macOS a queued job has the same priority as a process in an ordinary shell.

## Sandboxed agents

The daemon runs outside the sandbox of the agent that calls qrun, and so do its jobs.
That keeps one agent's sandbox from trapping another agent's job. It also means that an
agent which is allowed to reach qrun can run commands outside its own sandbox. The
README says so where it explains how to allow qrun in a sandbox. Only the user who owns
the daemon can reach it: its directory has mode 0700.

## When the daemon goes away

- The queue is kept on disk. The next command starts the daemon again, jobs that were
  queued stay queued and run in order, and no group is left paused.
- A job that was running when the daemon was stopped is killed with it, and is reported
  as killed (exit 137).
- A `run` or `wait` that is blocked at that moment starts the daemon again and goes on
  waiting.

## After a crash

When the daemon dies without stopping its jobs (`kill -9`, out of memory, a bug), the job
it was running is ended as well, at the latest when the next command starts the daemon
again. It is reported as killed (exit 137): its own exit code can no longer be known. No
queued job starts before the processes of that job are gone, so jobs never overlap.
Queued jobs are kept, as above.

Not yet built: see the ticket named in the
[decision](../decisions/2026-12-24-crash-fix-in-milestone-1.md).

## Errors

- The daemon cannot be started or reached: one line with the reason and the path of the
  daemon's log, exit 2.
- The path of the socket is too long for the system (about 100 characters; it lies in
  `QRUN_HOME`): one line, exit 125.
