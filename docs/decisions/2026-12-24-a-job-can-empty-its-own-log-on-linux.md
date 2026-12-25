# On Linux a job that opens `/dev/stderr` or `/dev/stdout` still empties its own log

| Field | Value |
|---|---|
| Date | 2026-12-24 |
| Made by | agent |
| Ticket | 2026-12-24-linux-dev-stderr-empties-log.md |
| Status | to review |

## Decision

A job keeps writing straight into its log file. On Linux that means: `> /dev/stderr`, `> /dev/stdout` and
`| tee /dev/stderr` in a job empty the log, and what the job printed before is lost. The docs say so, and
that `>&2` is safe. The exit code is right in any case. macOS is not affected.

## Why

- Priority 1 in [goals](../goals.md) is the right exit code, no lost job and no overlap. Each way to keep
  this output puts one of these, or a process that a job started on purpose, at risk for every job. The
  loss hits only jobs that open these paths.
- It is how Linux treats every file: `sh script > file 2>&1` without qrun loses the same lines.
- Priority 3, simplicity: qrun stays a thin layer over pueue, which gives a job a file.

## What was measured

On Ubuntu 24.04, with `seq 1000`, then `oops` written in the way named, then `echo last`:

| `oops` written with | Saved log |
|---|---|
| `>&2` | all 1002 lines |
| `> /dev/stderr` or `> /dev/stdout`, in `dash` and in `bash` | `oops`, 3888 NUL bytes, `last` |
| `\| tee /dev/stderr` | `oops`, 3888 NUL bytes, `oops`, `last` |
| `>> /dev/stderr` | the 1000 numbers and `last`; `oops` was overwritten |

## Alternatives considered

- **A pipe between the job and its log.** Something has to read it, and the job may leave a detached
  process that still holds it ([daemon](../features/daemon.md), "What a job leaves running"). Tried with
  plain shell lines and a detached process that prints a line after 3 seconds:
  - Read the pipe to its end: the job was over after 3 seconds and not at once. A detached server would hold
    up the queue for ever.
  - Stop reading when the job ends: the detached process was killed by its next line of output (SIGPIPE).
    With a file it lives on.
  - Let the reader live on after the job: the job is over before its last lines are in the log, so `run`
    could report a failed test without its error. The reader would also be one more process per job that
    must outlive `cancel` and be found after a crash. If it dies, the job dies at its next line of output.
- **Open the log in append mode for the job.** One more redirection in the shell line that starts each job.
  It removes the NUL bytes and makes `>> /dev/stderr` right, but `>` still empties the log: the
  1000 lines were gone in this trial too. If the log could not be opened again, the job would not start.
  Too little for a change to how every job starts. So the log is not opened in append mode: the NUL bytes
  stay in it, and the report leaves them out ([decision](2026-12-24-what-a-report-leaves-out.md)).
- **A terminal instead of a file.** Programs would print colours and progress bars, and what is
  detached has the same trouble as with a pipe.

## Consequences

- Updated: [log](../features/log.md), [run](../features/run.md), the README.
- The test `only_linux_lets_a_job_empty_its_own_log` holds both sides. If its Linux half fails one day
  because nothing is lost any more, these docs are to be changed.
