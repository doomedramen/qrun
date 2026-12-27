# A stopped wait says that its job goes on from the moment it knows its task until it prints the result, and not as process 1

| Field | Value |
|---|---|
| Date | 2026-12-27 |
| Made by | agent |
| Ticket | 2026-12-26-stopped-wait-says-the-job-goes-on.md |
| Status | to review |

## Decision

The human chose the line and its text. These are the details ([run](../features/run.md), "When it is stopped"):

1. **From when.** `run` has the line as soon as it knows the task it has queued or attached to, before its first note. `wait` has it
   once it has seen its task in the daemon.
2. **Until when.** Until the result is about to be printed, also while qrun knows that the job has ended and saves its log. While the
   result is printed, a signal ends the command without the line.
3. **Process 1.** A `run` or `wait` that is process 1 of a container handles no signal, so all is as before: the system keeps the
   signal from it, and it goes on.
4. **How.** A signal handler writes a line that was made before and ends the process by the same signal. It asks first whether stderr
   takes the line. If another process fills stderr between that question and the write, a timer ends the process after one second.
   If stderr takes the line at that time after all, the process has only had no time to write it, and gets one more second
   (added on 2026-12-27 with `2026-12-27-hangup-test-signals-a-job-that-is-gone.md`).
   Further signals are held back until then. If a different one comes in the same moment, the process ends by one of the two.

## Why

- 1: before that the line would name a task that may not exist.
- 2: until the result is printed, the caller has nothing, and `qrun wait 12` is what it needs. That is right too if the job has just
  ended. Once a part is printed, "goes on" is wrong, and the caller sees that there was a result.
- 3: the job would end with process 1, so the line would be wrong. And with a handler the signal would end a command that it does not
  end today, and its job: a lost job, which is the first point of the [priority order](../goals.md).
- 4: a handler runs whatever the command is blocked in, and a program that is started does not inherit it. `timeout` sends its
  signal twice, so without holding back the second one the line would sometimes be missing.

## Alternatives considered

- A thread that waits for the signals: they have to be blocked in all other threads, and a started program inherits that. While the
  thread writes, a further signal is held back as well.
- Another line for a job that has ended (`task 12 has ended: qrun wait 12 prints its result`): one more text, for a moment that hardly
  anybody meets.
- A non-blocking stderr, in the place of the timer: that setting belongs to all processes that share the stderr.
- To go on waiting after the first signal and end at the second: against "ends by the same signal".

## Consequences

`docs/features/run.md`, `docs/features/submit-wait.md`, `docs/architecture.md` and the README describe it.
