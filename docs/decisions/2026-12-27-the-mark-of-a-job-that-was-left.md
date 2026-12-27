# A job whose waits were all stopped is marked `(nobody waits)`, in the table only, and a task has a file that says so

| Field | Value |
|---|---|
| Date | 2026-12-27 |
| Made by | agent |
| Ticket | 2026-12-26-status-tells-whose-job-was-left.md |
| Status | to review; point 5 is overturned by 2026-12-27-how-status-names-the-project.md: the directory has no fixed width, and is cut and counted as before |

## Decision

The human chose that `status` marks such a job and shows the end of a long directory. These are the details
([status](../features/status.md), "The mark"):

1. **The words** are `(nobody waits)`, before the command: `(nobody waits) cargo test`.
2. **`--json` does not have it.**
3. **When qrun is not sure, there is no mark.** That is so for a job that an older qrun has queued, for one with a wait that ended with an
   error (its caller was told), and whenever a file cannot be written, read or locked. A wait that cannot have the lock deletes the
   file; where it may do neither, an older mark stays.
4. **How it is known.** Each new task gets a file of its own, `waited/ID`, before the daemon has the task. A wait locks it, and then
   writes into it that there was one. `status` asks the system whether a lock is there, and takes none.
5. **A cut directory** begins with `…` and fills its 28 columns, counted as a terminal shows them. The crate `unicode-width` knows how
   wide a character is. pueue brings it along already, so nothing new is built in.

## Why

- 1: it is true word for word and needs no docs. It says what is so now, not what somebody wanted or what is to be done. Whoever wants to
  cancel sees the directory beside it. In front of the command, at least its start is still seen in a window of 80 columns,
  where `--watch` cuts the end of a line, and only a line with the mark gets longer (priority 2 in [goals](../goals.md), small output).
- 2: a field is an invitation to a script that cancels all that have it, and the job of an agent that comes back after a time limit is
  among them. A field can be added at any time, and not be taken away.
- 3: a person may cancel a job because of the mark, so a wrong one can cost a job (priority 1, no lost job). A missing one costs a question.
- 4: the file is there before the task, so a wait that starts at once cannot be missed. The lock comes before the text, so there is no
  moment in which a wait that begins looks like one that was stopped. The system ends a lock with its process, also after KILL, so no process id
  is looked at: one can be given again, and in a container it means another process. A lock of `fcntl` can be asked for
  without taking it, so a `status`, however slow, is in nobody's way, and it can be held on a file that may only be read, as in some sandboxes.

## Alternatives considered

- **Other words**: `wait stopped` (next to the column `WAITED`, it reads as if the job no longer waited for its turn), `caller gone` (often wrong:
  after a time limit the agent is there and comes back), `abandoned`, `orphan` (a judgement, which invites others to cancel).
- **A sign at the state**, such as `running*`, with a line below the table that explains it: whoever looks for one line with `grep`, or has a
  low window, does not see the explanation.
- **A column of its own**: every call would pay for it.
- **The files in `waits/`** for each `run` and `wait`, as the finding proposed. An older qrun deletes one of them that has no lock, and
  then a job that was left looks like one that was only submitted. They are read under the lock of qrun, which
  `status` does not take, and each has to be tried with a lock that a wait could need in that moment. And nothing there tells a job of an
  older qrun, whose waits leave no file. So `waits/` stays as it is, and with it the check for jobs that wait for each other.

## Consequences

- An older qrun beside this one: its `run` or `wait` outside or inside a job leaves nothing in `waited/`. If it waits for a job that
  this version has queued, and each wait of this version was stopped, the mark is wrong. Nothing can show that wait. The
  jobs that were queued before an upgrade never get the mark.
- Updated: [status](../features/status.md), [cancel](../features/cancel.md), [architecture](../architecture.md), the README.
