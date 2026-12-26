# The program does what the docs say; seven decisions that wait for the human do not say what has replaced them

Date 2026-12-26. Track: docs against code. The question: the human is about to review milestone 2 and with it the
decisions that agents made. Does each of those records still say what the program does, and do the README and the docs of
the commands still agree with it after the changes of the last two days?

## Answer

| | What | Goes to |
|---|---|---|
| 1 | 30 records have the status `to review`. In 7 of them a point was changed by a later record, and their status does not say so. 3 others do say it | `2026-12-26-mark-what-later-decisions-changed.md` |
| 2 | 2 records that the human has accepted have the same gap | same ticket |
| 3 | Four remarks in `STATUS.md` say that something was not yet tried or looked at, and it has been since | same ticket |
| 4 | Two small wording errors, in run.md and cancel.md | same ticket |
| 5 | README and the docs of the commands against the program: no difference found | nothing to do |

Nothing here breaks "Must never happen" in [goals](../goals.md) or a "Done when" of milestone 2, so the ticket is filed for
milestone 3. But parts 1 and 2 are of most use before the review pack is built: it links every record that is `to review`,
and the human's yes makes them all `accepted`, the replaced points included.

## How this was found

- All 55 records in [decisions](../decisions/README.md) were read, those that the human has accepted without their
  "Alternatives considered". Each "overturns", "amends", "corrects", "widens" and "replaced" was followed to the record that it
  speaks of.
- macOS (Darwin 27.2.0), a copy of the installed `qrun` (0.1.0, built from `main`), a `QRUN_HOME` of its own, about 30
  short jobs.
- A script looked up 526 links in the README, the docs and the open tickets, with 89 named sections, and another one
  compared the 68 messages of qrun that the docs quote with the strings in `src/`. What the scripts could not match was
  looked at by hand.

Not checked: Linux; [daemon](../features/daemon.md) sentence by sentence, which `2026-12-24-tests-for-the-daemon.md` does; a full
disk, a crash and a sandbox on Linux, where only the records were compared with each other and with the docs. Two records
that `2026-12-25-group-with-a-process-of-another-user.md` changes are left to that ticket.

## 1. Records that wait for the human

| Record (2026-12-24-) | What it says | What holds now, and by which record |
|---|---|---|
| `report-of-a-job-that-never-started` | 4: a job whose end nobody knows keeps the word `error` | `result unknown` (`2026-12-24-results-the-queue-file-lacks`). The word `error` is no longer in `src/` |
| `refuse-the-wait-that-closes-a-circle` | "Nobody is refused by a guess"; the refused command "may run without qrun" | A job can be refused although nobody would have waited for ever, and a command that is already a task is not to be run again (`2026-12-24-what-a-refused-command-is-told`) |
| `how-a-finished-job-is-cleaned-up` | What is ended: the processes of the job's process group | Also what those have started in a group of its own (`2026-12-24-which-processes-belong-to-a-job`) |
| | If the daemon dies meanwhile, the next one goes by the rules for a job that was running | If it had noted the result, the job keeps it, and what cannot be ended holds up nothing (`2026-12-25-a-finished-job-is-cleaned-up-as-pueue-notes-its-end`) |
| `results-the-queue-file-lacks` | 5: a refused job is stashed and removed; if it has started by then, it is queued | It is stashed for 10 seconds only, and there is a third end, `the job may have run, or may run later` (`2026-12-25-cancel-has-the-queue-saved-first`, 3; `2026-12-25-not-queued-only-when-certain`) |
| `how-a-cut-line-looks` | 2: a cut line is printed without its codes | It can end with three codes that take a colour back (`2026-12-24-what-a-report-leaves-out`) |
| `limit-on-the-whole-report` | 3: the header names the log | It does not (`2026-12-24-details-of-the-notes`, 5). The text says so, the status does not |
| `milestone-2-details` | 2: only a line has a limit; one for the whole output was turned down | The whole has one of 25,000 characters (`2026-12-24-limit-on-the-whole-report`), and a cut line shows its end too (`2026-12-24-how-a-cut-line-looks`) |

In each case the newer record names the older one, and the feature doc has the newer rule. Only who opens the older record
first is misled. Seen in the program:

```
$ qrun run -- sh -c '(timeout 34 sleep 34; :) & sleep 0.7'     # timeout makes a process group of its own
qrun: task 20 ok (exit 0), ...                                 # 0.2 s later neither timeout nor sleep is alive
$ qrun run -- sh -c 'qrun run -- echo x & sleep 1; echo went-on'
qrun: 2 lines
qrun: task 21, the job this command runs in, already holds a place in group heavy; run this command without qrun
went-on
$ qrun run -- sh -c 'seq 80; printf "%0600d\n" 7'
qrun: last 60 of 81 lines
```

In the second one the inner `run` is refused, although its job goes on and ends by itself. A cut line after a red one ended with
`ESC ( B`, `\x0f` and `ESC [ 0 m`.

The practice is there: six records say in their status which part of them was overturned and by what. The
[README of the folder](../decisions/README.md) does not mention it. It knows only `overturned by` for a whole record.

## 2. Records that were accepted

- `2026-12-24-end-jobs-of-a-dead-daemon`: "A job that leaves its process group is not ended; `cancel` does not end it either."
  Overturned by `2026-12-24-which-processes-belong-to-a-job`. Its status names two other changes, not this one.
- `2026-12-24-cancelled-result-of-lost-daemon`: "The result is deleted only when the task is seen to be still there." It is now also
  deleted when the task is gone but the removal was not saved, or came too late to be certain
  (`2026-12-25-cancel-has-the-queue-saved-first`, 2, and `2026-12-25-cancel-holds-a-queued-job-first`, 2; the end of `cancel`
  in `src/cmd.rs`). What the record decides about a daemon that is lost for good still holds.

The human accepted both in milestone 1. The change to the first follows from their own answer 3 in the
[review pack](../decisions/2026-12-24-review-pack-recommendations.md); the second is a detail of correctness. Neither needs a
new question. Both belong among the decisions that the next pack shows, and there they are, in the newer records.

## 3. STATUS.md

Under milestone 2, two lines say of the CI that its result was "not yet looked at". Under milestone 1, two say "not yet run
there" and "not yet run on Linux". The CI has run on macOS and on Linux with and without systemd since; the last run on
`main`, of `073f397`, was a success (`gh run list --branch main`, 2026-12-26).

## 4. Wording

- [run](../features/run.md), "After the job": what the job "leaves running in its process group is ended with it". Also what that has
  started, as [daemon](../features/daemon.md) says.
- [cancel](../features/cancel.md): "It is not an qrun error".

## 5. What held

- `run`: the note, the headers, the result line, 60 lines, the cut line, exit 1, 3, 125, 137; a job killed by a segfault.
- A background process and one under `nohup` are gone after the job; with `set -m; CMD &`, as the README gives it for macOS,
  it lives on.
- `submit` and `wait`: the id alone on stdout, the note on a result that nobody has read, `not started` for a deleted directory,
  the same again from the saved result, an id that was never given.
- `status`: the table, the line for a repeated call, the JSON.
- `cancel`: a queued job (130, `ran 0s, no log`), a running one that waited for another, one that had ended.
- `log` of a cancelled job and of one that never started: `no log`, exit 125.
- A job's umask, limit on open files and added variables. A `run` in another group inside a job.
- A missing command and an empty group name: exit 125. A `QRUN_HOME` that is a file: one line with the path of the daemon's log,
  exit 2. A macOS sandbox without network, and one without writing: the line that names the sandbox, exit 2.
- Every relative link leads to a file that exists and to a heading that is there.
