# A cancelled job leaves the job it queued, and the next run takes that one's old result

Date 2026-12-24. Track: use it as an agent. The question: how do the parts merged today work together
when a job itself calls qrun: the refusals, the bounded output, `cancel`, a crash, and the daemon that ends
itself when idle?

## Answer

| | What happens | Docs | Goes to |
|---|---|---|---|
| 1 | `cancel` ends a job but not the job it queued and waited for. After an edit, the same command attaches to that one and reports the result from before the edit, exit 0 | not mentioned | new ticket |
| 2 | A refused `wait` says "run this command without qrun", which is impossible for a `wait`, and the task stays queued | the message is as documented | item 11 of `2026-12-24-small-cli-faults.md` |
| 3 | A job is refused with "would wait for itself" though the job named waits for nobody and would end, or though a place is free | as documented, but two sections of `run.md` differ | same item for the words, idea for the rule |
| 4 | "full log" of the outer job holds only the cut output of the inner one | as documented | idea |
| 5 | Crash of the daemon while one job waits for another: right | as documented | - |
| 6 | A process left by a job calls qrun after the idle daemon ended itself: right | as documented | - |

## How this was found

macOS (Darwin 27.2.0), the release build of `main` with `src/` as of `31dfe2c`, two private `QRUN_HOME`s,
groups with limit 1 unless said otherwise. Every output below is from a run; paths are shortened.

## 1. Cancel, edit, run again: the old result

`suite.sh` runs `qrun run -g gpu -- ./build.sh`. `build.sh` reads the file `version`, works for 6 seconds
and prints what it had read. The agent queues `suite.sh`, sees its mistake, cancels, edits, and runs it again:

```
$ echo old > version; qrun submit -- ./suite.sh     # task 20, which queues task 21
$ qrun cancel 20
qrun: cancelled task 20
$ echo new > version; qrun run -- ./suite.sh
qrun: queued task 22 in group heavy
qrun: 4 lines
qrun: identical command already queued or running, attached to task 21
qrun: 1 line
tested old
qrun: task 21 ok (exit 0), waited 0.1s, ran 6.3s, log .../logs/20261224-173933.155120Z-21.log
qrun: task 22 ok (exit 0), waited 0.3s, ran 5.1s, log .../logs/20261224-173934.508034Z-22.log
```

- `cancel` kills the process group of task 20. Task 21 is a job of its own, so it goes on, and nothing says
  so. If it was still queued, it starts later all the same (seen: it ran 6 seconds for nobody).
- The "attached" note is in the output of the outer job, so it is shown only if it is among the last 60
  lines. The better note of `2026-12-24-notes-of-run-and-submit.md` ends up in the same place.
- `submit` in a job hands work over on purpose, and that work should go on. The two can be told apart: a
  `run` or `wait` that goes on has a file in `waits/` with the ids of both jobs (`src/deadlock.rs`).
  At the moment of the cancel that file says that task 20 waits for task 21.
- Another job or a terminal may have attached to task 21, so ending it without asking could take a job
  from somebody else. Files exist only for waits inside jobs, so qrun cannot see a wait from a terminal.

## 2. A refused `wait` gives advice that cannot be followed

The README names `submit` and then `wait` for long jobs. In a script that is itself queued:

```
qrun: queued task 18 in group heavy
qrun: task 17 already holds a place in group heavy and would wait for itself; run this command without qrun
wait exit 125
```

"This command" is `qrun wait 18`. Task 18 stays queued and ran right after task 17. An agent that takes the
advice for the job's command runs the job twice, the second time beside the queue.

## 3. Refused, though nothing would have waited for ever

Job A in `heavy` submits X in `gpu` and works on, waiting for nobody. X calls `run -g heavy`:

| A goes on for | X |
|---|---|
| 5 s | `qrun: task 0 already holds a place in group heavy and would wait for itself; run this command without qrun`, exit 125 |
| 0 s | waits, runs, `ok (exit 0)` |

So the same scripts pass or fail depending on which is faster, and the line is not true: A would have ended,
and X with it. In a group with limit 2, a job that is alone in it is refused too, though the second place is
free ("task 19 already holds a place in group two and would wait for itself").

Both follow "Inside a job" in `docs/features/run.md`: every unfinished job up the line holds its group. The
next section there, written later, says that a call "is refused only if it closes the circle", and that it
waits as usual while a place is free. `src/deadlock.rs` can already tell both cases. It cannot replace
`src/holders.rs` as a whole: it knows nothing of waits in another `QRUN_HOME`, of jobs that run an older qrun,
or of a wait whose file could not be written.

## 4. Two reports, one inside the other

An outer job runs an inner one that prints 500 lines and exits 3:

```
qrun: last 60 of 65 lines, full log .../20261224-173839.049951Z-10.log
443
...
500
qrun: task 11 failed (exit 3), waited 0.1s, ran 0.3s, log .../20261224-173839.440821Z-11.log
outer: inner exit 3
qrun: task 10 failed (exit 3), waited 0.2s, ran 0.9s, log .../20261224-173839.049951Z-10.log
```

- The exit code goes through both, the size keeps its limit (60 inner lines of 480 characters: 24,643
  characters in all), and the inner result line with its log is kept, also with `--tail 5`.
- "last 60 of 65 lines" hides that 440 lines are missing, and the log called full does not have them. The
  inner header that says so is one of the lines left out. The way to them is the log in the inner result line.

## 5. What was checked and is right

- **Crash.** `kill -9` of the daemon while task 7 waited for task 9, with task 8 queued: tasks 7 and 9 were
  reported `killed (exit 137)`, no process of task 9 was left after 4 seconds, and task 8 ran once a command
  came. A new daemon was up before any command from outside, so the `run` inside task 7 must have started it.
  Task 8 was still queued then, 4 seconds after the crash: most likely the new daemon ended that `run` with
  its job before it could resume the groups. The next command did that, as after any crash.
- **Idle end.** A process that a finished job had left called `qrun run` 2 seconds after the daemon had ended
  itself: a new daemon started, the job ran, and the finished job that it came from held nothing. Its
  own result, not collected before, was still there for `wait`.

## What it means for this project

Jobs that call qrun are safe against hanging, and the weak side is now what the outer job's reader is told.
The README advises against such jobs, but part 1 also hits those that follow it, because calls in
another group are allowed.
