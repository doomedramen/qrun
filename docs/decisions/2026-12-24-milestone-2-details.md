# Details of the milestone 2 behaviours are settled as the feature docs now state

| Field | Value |
|---|---|
| Date | 2026-12-24 |
| Made by | agent |
| Ticket | (plan of milestone 2) |
| Status | to review; point 2 is changed by 2026-12-24-limit-on-the-whole-report.md (without `--tail` the whole report has a limit too, of 25,000 characters) and by 2026-12-24-how-a-cut-line-looks.md (a cut line shows its start and its end) |

## Decision

The gap audit of milestone 2 found these points open. Each is now in the doc named.

1. **The reader of the output goes away** (`| head`): no message, and the exit code is the one
   the command would have had. Another failure to write is one line; `run` and `wait` still
   exit with the job's code ([architecture](../architecture.md), "Exit codes").
2. **Size of the output**: `run` and `wait` print at most 500 characters of a line, and then say
   how many are missing. Of a line overwritten with `\r` only the last text counts
   ([run](../features/run.md), "Output").
3. **A job that calls qrun for a group it holds** is refused with one line, exit 125, as long as
   the task that holds the group is unfinished ([run](../features/run.md), "Inside a job").
4. **A job that could not be started** is `not started (exit 125)`
   ([run](../features/run.md), "Errors").
5. **A job's input is empty** ([run](../features/run.md), "Behaviour").
6. **`cancel` on a job that had already ended** says so and gives its result, exit 0
   ([cancel](../features/cancel.md)).
7. **A finished job that nobody collected** is removed from the daemon 7 days after its end
   ([log](../features/log.md), "Pruning").
8. **Each feature doc names the tests of its statements** under "Works when"
   ([docs](../README.md), "Writing a doc").

## Why

- Priority 1, correctness: 1, 3, 4 and 6. The exit code tells how the job went, whoever reads
  the output. A refusal can be read and acted on; a job that waits for itself stops the queue.
- Priority 2, small output: 2. With the default of 60 lines the most is about 30,000 characters.
  Compiler errors and failed assertions fit into 500.
- Priority 3, simplicity: 5 and 7 follow what other queues do and the 7 days that saved logs
  already have.
- 8 makes the milestone's "every statement is covered by a named test" something that can be
  checked.

## Alternatives considered

- For 1, exit 141 as a program ended by SIGPIPE: says nothing about the job.
- For 2, one budget for the whole output: one long line would then hide the lines after it.
- For 3, run the inner command directly in the outer job's place: the inner `run` would have no
  task id, no log and no result file, and two groups could be held with one of them unseen.
- For 6, an error: what the caller wanted, that the job no longer runs, is true.

## Consequences

The docs named above describe this before it is built. The tickets of milestone 2 build it.
