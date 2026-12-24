# An id names a different job as soon as the first one is collected

Date 2026-12-24. Track: races and identity. The question: when several qrun processes
work on one queue, can one of them get, or end, another one's job?

## Answer

Yes, in three ways that are defects. Two more give an agent a result it did not ask for,
in the way the docs describe or leave open.

| | What happens | "Must never happen" | Goes to |
|---|---|---|---|
| 1 | `wait ID` and `cancel ID` act on another agent's job that has been given the same id | wrong exit code, lost job | new ticket |
| 2 | An attached `run` reports the result of another job created in the same second | wrong exit code | `2026-12-24-saved-result-line.md`, which had this from reading only |
| 3 | Of two waiters with a different `TZ`, one gets `task 0 is gone`, exit 125 | wrong exit code | criterion added to the same ticket |
| 4 | Dedupe attaches to a job with another environment, or one started before the files changed | - (documented) | idea |
| 5 | A job whose `run` was killed ends unread, and the same command then runs again | open: the docs do not say | idea |

Part 1 is edge case 3 of the [spec research](2026-12-24-spec-research.md), which had no
ticket. It matters more now that qrun has a daemon of its own.

## How this was found

macOS (Darwin 27.2.0), the release build of `main` with `src/` as of `fcc1221`, a private
`QRUN_HOME`, group `heavy` with limit 1. Every output below is from a run. The branch of
`2026-12-24-report-cancelled-queued-task.md` was read, not run: it does not change any of this.

## 1. The id is given out again

pueue gives a new task the highest id it holds plus 1 (`State::add_task`, `pueue-lib`
0.32.0), and qrun removes a task once it is collected. So when the newest task is collected,
the next one gets its id. On a queue that keeps running empty, every job is task 0.

`run` is safe: it remembers the creation time of its task. `wait` and `cancel` know only the
number, and take whatever live task has it.

**A second look at a result.** A had submitted a job, waited for it, and seen it pass. Then
C submitted one. A waits for its id again:

```
ids: A 20, C 20
qrun: 1 line
C
qrun: task 20 failed (exit 9), waited 0.1s, ran 3.3s, log ...-20.log
```

**Somebody else collected it.** A submits a job (id 0) and has not waited yet. B runs the
same command, is attached to it, and so collects it. C submits another job, which gets id 0.
A's first `wait 0` prints C's output and exits with C's 9. A's own job had passed.

**Cancel.** A cancels the id of its finished job, 20. By now that is C's job:

```
qrun: cancelled task 20
```

and C's `wait` says `killed (exit 137)`.

The extra line planned in `2026-12-24-saved-result-line.md` does not help here: it is printed
only for a saved result, and all of these are live tasks. `log ID` looks its task up in the
same way (read, not run).

**What would fix it.** Not tried:

- *A number of qrun's own.* qrun already gives each task a label of its own, to find it again.
  If the label held a number from a counter that only goes up, and that number were the id
  that qrun prints and takes, no id would ever come back. The counter can be kept under the
  lock that `queue` holds anyway.
- *Leave the newest task in the daemon* until a newer one exists, so that pueue counts on.
  Less code, but a queued task that is cancelled has to be removed, and its id comes back.

## 2. Two jobs in one second share a file

Saved results are named by second and id. A runs `sh -c 'true; exit 0'`, B runs the same and
is attached. B is held up (`kill -STOP`), A ends, C runs `sh -c 'exit 7'`, B goes on
(`kill -CONT`). In six rounds of six, A's and C's results had the same file name. B's output in
the last round:

```
qrun: identical command already queued or running, attached to task 0
qrun: no output
qrun: task 0 failed (exit 7), waited 0.1s, ran 0.3s, log ...20261224-134653-0.log
```

B's job had passed. Without the pause B normally reads its result in time, because it asks
every 250 ms and C's job needs longer than that. The recipe can serve as the test.

## 3. The file name depends on the caller's time zone

`stem` in `src/cmd.rs` turns the creation time into local time, and local means the `TZ` of
the qrun process. Whoever collects the task names the file, and another waiter looks for a
different name:

```
TZ=UTC qrun wait 0          qrun: task 0 is gone (cancelled or already removed?)   exit 125
TZ=Asia/Tokyo qrun wait 0   qrun: task 0 ok (exit 0), ... 20261224-224629-0.log    exit 0
```

Test scripts and containers often set `TZ=UTC`. From reading only: "newest" is decided by
sorting these names, so it is also wrong for an hour when the clocks go back.

## 4. Dedupe compares the command, the directory and the group, and nothing else

That is what [run](../features/run.md) says, and it is what happens:

- `MODE=old qrun run -- sh -c 'sleep 2; echo mode $MODE'`, and 0.7 s later the same with
  `MODE=new`: the second prints `mode old`, exit 0.
- `qrun run -- sh -c 'cat src; sleep 2'`; `src` is changed after 1 s and the command run
  again: the second prints the old content, exit 0.

The second is the ordinary loop of an agent: start the tests, see a mistake, fix it, start
the tests again. The result it gets is that of the code before the fix. The "attached" note
on stderr is the only sign.

## 5. A result that nobody has read

`run` is killed after 0.8 s, as a harness does at its time limit. The job ends shortly after.
`status` says `queue empty`. The same command, given again, runs a second time. The first
result is still there, and `wait 0` prints it, but nothing tells the agent so.

## What held

- Six identical `run`s at the same moment: one job, and all six exit with its code 5.
- 20 different `run`s, each killed with SIGKILL 3 to 60 ms after its start: all 20 jobs ran,
  none twice. All of them had printed their "queued" note by then, so a kill before the
  task is queued was not covered.
