# A job is ended from the outside in, and nothing of it goes on meanwhile

| Field | Value |
|---|---|
| Date | 2026-12-25 |
| Made by | agent |
| Ticket | 2026-12-25-macos-ends-a-stopped-job-early.md |
| Status | to review |

## Decision

Which processes belong to a job, and that all of them are stopped first, stays as in
[that decision](2026-12-24-which-processes-belong-to-a-job.md). The order in which they are killed (`src/tree.rs`), for
`cancel`, for a daemon that stops, and after a crash:

1. What is outside the job's own process group. Then a new look, until nothing is left there.
2. The job's own group, but its first process.
3. The first process, by the caller, as before.

In both groups of processes a process is killed once those that it has started are gone.

**On macOS**, a process whose parent has ended (launchd has inherited it) is killed together with the leader of its
process group, the leader first. In the job's own group the leader is the first process of the job, so there steps 2 and 3
become one for these.

**What goes on again before it is killed** is stopped again.

**What cannot be ended outside the job's own group, after a crash**: all of that group stays stopped, not only what the
process was found through.

**What `cancel` says** of a job that ends with an exit code of its own before it is killed: `task ID had already
ended, failed (exit 3)`, as for one that ended by itself. `wait` gives the same result. qrun no longer causes this
itself. It is left for a signal from somebody else in these milliseconds.

## Why

- When a process ends that launchd has inherited, macOS takes its process group for orphaned and sends SIGHUP and SIGCONT to
  it if something in it is stopped. This also happens when a parent is killed just before its child: launchd inherits
  the child for that moment.
  - The first process died of it while others were alive, 6 of 6 times in the new test, with up to 42 processes left. The
    daemon could start the next job then.
  - A first process that ignores or catches SIGHUP went on. It saw its command killed and ran the next line of its script. A
    cancelled job was reported as `ok (exit 0)` that way.
  - The same happened in a process group that the job had made.
- Priority 1 in [goals](../goals.md), correctness: jobs do not overlap, and a result is right.
- A process that has its SIGKILL does not run again, so the leader first, right before the process whose end causes the
  signal, leaves it no time.
- The line of `cancel`: the job had ended before the kill, and with this code. `cancelled` would contradict `wait`.

## Alternatives considered

- **Only the order: outside first.** Repairs the overlap, but a job that ignores SIGHUP still goes on, and can end with `ok`.
- **To kill the job's own group with one signal, first process included, in every case.** With the daemon of an older qrun,
  which does not wait for what a finished job leaves, every `cancel` could overlap for a moment.
- **To say `cancelled` of a job with a code of its own.** `wait` prints that code.
- **A line of its own, `ended while it was cancelled`.** One more form for something that hardly happens any more.

## Consequences

- With the daemon of an older qrun, on macOS, the next job can start some milliseconds before what `(CMD &)` has left in the job's
  own group is gone. It has its SIGKILL by then. The daemon of this version waits for it
  ([decision](2026-12-25-a-finished-job-is-cleaned-up-as-pueue-notes-its-end.md)).
- The deeper the row of processes in a job, the longer its end takes: about 2 ms for each one that has started the next.
- Nothing changes on Linux but the order.
- Updated: [cancel](../features/cancel.md), [daemon](../features/daemon.md).
