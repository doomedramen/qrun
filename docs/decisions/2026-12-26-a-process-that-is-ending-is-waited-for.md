# On macOS, a process that is ending is waited for until it holds nothing any more

| Field | Value |
|---|---|
| Date | 2026-12-26 |
| Made by | agent |
| Ticket | 2026-12-25-two-tests-fail-now-and-then-on-macos.md |
| Status | to review |

## Decision

Before a job starts, what is left of the one before it has to be gone. A process counts as gone once only its exit code is
left, or nothing. One that is still ending is waited for, up to the time limit of 3 seconds that is there already.

- `group` in `src/jobs.rs` lists such a process with a mark, `ending`. It gets no signal and does not say whose
  the process group is: that is told by the others in it, or by the start of the group's first process.
- If only such processes are left (`Whose::Ending`), `end` waits. If the time is up, it goes on as if they were gone, also
  after a crash.
- Nothing changes on Linux. `/proc` shows a process as ended only after its files are closed.

## Why

- Measured on macOS 27.2 with a small program that listens on a port and is killed, 200 times: `proc_pidinfo`, which `group` asks, says
  "no such process" as soon as the process begins to end. In 199 of the 200 rounds `sysctl` still showed it then (`P_WEXIT`,
  not yet a zombie), and in 197 its port could not be bound. The longest took 36 ms. With 200 MB of memory it was 40 of
  40 rounds, 4 to 13 ms in the three that were printed.
- So a job could start and find the port or the lock of the job before it taken. Priority 1 in [goals](../goals.md) is
  correctness: jobs do not overlap.
- `src/tree.rs` asks `sysctl` and has always waited for this. Now both mean the same by "gone".

## Alternatives considered

- **Only to make the test count such a process as gone.** It runs no code, so that is not wrong by the letter, but the next job
  can fail because of it.
- **To hold up all jobs after a crash while such a process is there**, as for one that cannot be ended. It can hang
  in the system, `kill` does nothing to it, and it runs nothing. The queue would stand until the machine is restarted.
- **To take it for one of the job's processes like the others.** The system does not tell its family any more, so the whole group
  would count as unknown, and what still runs in it would not be ended in that time.

## Consequences

- A job starts up to some 40 ms later where the one before it left something that was just ending.
- Two versions at once: only the daemon does this, and nothing that is saved changes. Under the daemon of an older qrun
  it is as before.
- Updated: [daemon](../features/daemon.md).
- This was found while looking into a test that failed now and then, and is not why it failed: see the log of the ticket.
