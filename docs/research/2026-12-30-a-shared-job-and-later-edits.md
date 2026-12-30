# A job reads its files when it gets to them, and our notes say otherwise; in a second container it reads the wrong project

Date 2026-12-30. Track: races and identity. The question: a caller asks for a command that is already queued or running, and is attached to that job. When does it get
a result that is not the result of what it asked for, and does it see that? Builds on [part 4 of the first finding](2026-12-24-one-id-two-jobs.md) (edits and the
environment are not compared) and does not repeat it.

## Answer

qrun compares three things: the command line, the real path of the folder, and the group. The choice between a new job and an old one held in every round tried. What is wrong is what
the caller is told, and one case with containers.

| | What happens | What the caller sees | Goes to |
|---|---|---|---|
| 1 | A running job **does** see later changes, in every file it has not read yet. The result is of a mix of old and new code | the note says `it does not see later changes`, and `run.md` "the code before the edit" | ticket `2026-12-30-the-attached-note-is-not-true.md` |
| 2 | A job that waits reads its files when it starts. Edits made meanwhile, by its caller or by another agent in the folder, are tested instead of what was there | nothing, and no page for users says so | the same ticket |
| 3 | The note stands in the first line only. With `2>&1 \| tail -3`, or with `submit` and later `wait ID`, the report of an old job looks like that of a new one | nothing | an idea |
| 4 | Two containers share a `QRUN_HOME`: every job runs in the container of the daemon, with the files there | `ok (exit 0)`, for the other project | added to ticket `2026-12-29-containers-that-share-a-queue-overlap.md` |

## How this was found

macOS (Darwin 27.2.0), the installed 0.2.0 with a `QRUN_HOME` and so a daemon of its own, group `heavy` with limit 1. Part 4: two containers of `ubuntu:24.04` in OrbStack, with a debug
build for Linux of the same day. One run each, except where a number of rounds is given.

## 1. "It does not see later changes" is not true

`check.sh` is what many projects queue: several steps, one after the other. Here `cat a; sleep 3; cat b`. A starts it. After 1 s both files are changed from `old` to `new`, and B runs the
same command:

```
qrun: identical command already running for 1.0s, attached to task 173; it does not see later changes
qrun: 2 lines
old
new
qrun: task 173 ok (exit 0), waited 0.0s, ran 3.3s, log ...
```

The same with a branch: A runs `sh t.sh` (`sleep 2; cat f`) on `main`, somebody switches the folder to `other` after 0.7 s, B runs it there. Both get the file of `other`, and B is told that
the job does not see the change.

What an agent concludes wrongly: "this is the state before my edit". So it takes a failure that its half-finished edit has caused for an old one, and a pass for a proof that the
old code was good. The block for agents has it right: the job "may miss your latest edits".

## 2. A job that waits is a job of later files

The caller is alone here. It queues `check.sh` behind another job, changes both files 0.5 s later, and gets `new`, `new`, with `waited 2.9s`. That is how a queue has to work, but
neither the README, the block nor `docs/using.md` says it. The queue can take an hour, and the block tells agents to put the wait into the background, so an agent that
goes on editing is the ordinary case. "Measure the old version, then change it" gives the new version twice.

Two agents in one folder, and a script with a common name, which is what our own advice leads to ("put the script into a file"):

| Step | |
|---|---|
| A writes `job.sh` (`echo work of A`) and runs `qrun run -- sh job.sh` | queued, 1 ahead |
| B writes its own `job.sh` (`echo work of B`) and runs the same | attached, 1 ahead |
| A's report | `work of B`, `ok (exit 0)` |

B has what it asked for. A has B's result, and no sign of it.

## 3. The sign is easily lost

The same edit as in part 1, with the call that agents like to make, `qrun run -- sh check.sh 2>&1 | tail -3`:

```
old
old
qrun: task 174 ok (exit 0), waited 0.1s, ran 3.3s, log ...
```

`submit` prints the note, but `wait 175` a while later does not repeat it. The result line has the only number that could tell: `ran 3.3s` is longer than the call took.
No agent compares the two. How often agents cut the output like this was not counted.

## 4. Two containers, one queue, two projects

Containers `a` and `b` share `QRUN_HOME` in a volume. Each has a project of its own at `/work`, with a file `name`. A call in `a` came first and started the daemon.

| Call in `b` | Output |
|---|---|
| `qrun run -- cat name`, nothing else in the queue | `project-A`, `ok (exit 0)` |
| `qrun run -- sh -c 'sleep 2; cat name'` while `a` runs the same | attached, `project-A`, `ok (exit 0)` |
| the same from `/only-b`, which `a` does not have | `cannot start in /only-b: No such file or directory`, exit 125 |

So it does not take an attachment. The daemon runs each job where it lives itself. Projects at one path in every container (`/work`, `/app`, `/workspace`) are usual. A test suite then passes
or fails for another project, which `docs/goals.md` lists under "Must never happen". A shared `QRUN_HOME` is not recommended anywhere, but it is what somebody tries who wants
one queue for all containers, and [installing](../installing.md) says that `QRUN_HOME` may lie in a shared folder. The open ticket on such containers knew only the overlap.

## What B can do

To test its edits while the old job runs, B needs a job of its own. Today it can:

- wait and run again, which takes two turns;
- cancel the job. Then A gets `killed (exit 137)`, as [seen before](2026-12-26-a-day-with-only-the-readme.md);
- **change the command**: `qrun run -- AFTER=edit sh check.sh` was queued as task 180 behind 179, and saw both edits. A kept its result. No page says so.

## What held

- **The choice between old and new.** B changes the file and then runs the same command, at a random moment around the end of A's job (50 rounds) or around its start (50 rounds):

  | Note that B got | Rounds | B got the new file |
  |---|---|---|
  | `queued` | 8 | 8 |
  | `already queued, attached` | 35 | 35 |
  | `already running, attached` | 57 | 9 |

  So the first two notes can be trusted: such a job has all edits made before the call. In each round B's exit code was 0, as the job's.
- A link to a folder that is turned while the job runs: B gets a job of its own, in the new folder. The folder is compared by its real path.
- The same folder written in other letters (`Case`, `case`) on macOS: attached.
- Another group: a job of its own, at the same time as the first.
- `submit`, then the same with `run`, then `wait ID`: both say `failed (exit 7)`, and `wait` adds that it is a saved result.
- A folder that is deleted and made again under its name while a job runs in it: B is attached to the job in the deleted folder, and both get its error, `No such file or directory`, exit 1. Confusing, but not a
  wrong pass, and rare.

## Not looked at

- An upgrade in between: [tried on 2026-12-29](2026-12-29-what-binds-us-after-the-release.md), part 5.
- Real agents. What they conclude is reasoned from the texts, not observed.
- Sandboxes that show another folder at the same path (bubblewrap). By the code they are like part 4.
