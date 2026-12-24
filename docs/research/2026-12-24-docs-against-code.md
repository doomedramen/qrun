# The docs mostly match the binary; a job that cannot start is the main exception

Date 2026-12-24. Track: docs against code. The question: which statements in the README, the
feature docs and the architecture are not true of the binary built from `main`, and which
behaviour is written nowhere?

## Answer

| | What | Goes to |
|---|---|---|
| 1 | A job that cannot be started is reported as `error (exit 1)`, also for a bad `-C`, where the docs promise 125 | `2026-12-24-job-that-never-started.md` |
| 2 | A finished job that nobody waited for is never cleaned up | `2026-12-24-uncollected-tasks-stay-for-ever.md` |
| 3 | Small: an empty `QRUN_CONFIG`, `cancel` on a job that has ended, facts in no doc | added to `2026-12-24-small-cli-faults.md` |
| 4 | Four sentences were wrong or incomplete | put right with this finding |
| 5 | The README does not say that logging out of macOS ends the daemon | added to `2026-12-24-linux-logout-ends-the-daemon.md` |

None of the tickets has to be done before the review of milestone 1: none touches one of its
"Done when" lines. What the README got wrong about the present behaviour is corrected (part 4),
apart from what the two tickets in progress will change.

## How this was found

macOS (Darwin 27.2.0), the debug build of `main` at `8413d3a`, a private `QRUN_HOME` and
`QRUN_CONFIG`. Each command was run and its output compared with the docs; the rest was read in
`src/`. Paths of logs are shortened.

Left out: "After a crash" and "Errors" in [daemon](../features/daemon.md) and everything about
what an id is, because two tickets in progress change those. Not checked: Linux, the settings for
the sandboxes, and "Dogfooding" in the [architecture](../architecture.md).

## 1. A job that cannot start looks like a job that failed

[run](../features/run.md) says: bad directory, one line, exit 125. With a directory that does not
exist that is so. With a file:

```
$ qrun run -C file.txt -- pwd
qrun: queued task 0 in group heavy
qrun: 2 lines
Pueue error, failed to spawn task. Check your command.
Failed to spawn child 0 with err: Os { code: 20, kind: NotADirectory, message: "Not a directory" }
qrun: task 0 error (exit 1), waited 0.3s, ran 0.0s, log ...
[exit 1]
```

The same came back for a directory with mode 600, and for one that was deleted while the job was
queued. The last one can happen in ordinary use: an agent's worktree is removed while its job waits.
Exit 1 is what a failed test run returns, and the README says that the exit code is the job's own.
A command that does not exist is not such a case: the shell reports it, exit 127.

## 2. Jobs that nobody collects stay

`submit -- sh -c 'seq 100000'`, no `wait`. After it had ended, its file of 588,895 bytes lay in
`daemon/task_logs/`. With the date of the file set to 2026-12-01, another `run` was collected, which
prunes: the file was still there, and `status --json` said `[]`. Earlier uncollected jobs had also
survived a restart of the daemon. In the source, `prune_logs` looks only at the directory of saved
logs, and only `finalize` and `cancel` remove a task. pueue keeps the environment of each task in
`state.json`, so that stays too. Edge case 14 of the [spec research](2026-12-24-spec-research.md)
named this; no ticket did.

## 3. Small things

- `QRUN_CONFIG=` (empty) with a broken config file: the job ran in group `cpu` with no message.
  Without it: `bad config`, exit 125. An empty `QRUN_HOME` counts as not set.
- `submit -- sh -c 'echo passed'`, 1.5 s later `cancel 0`: `qrun: cancelled task 0`, exit 0. Then
  `wait 0`: `task 0 ok (exit 0)`. The same for jobs of 0.3 and 0.5 s that were cancelled after 0.8 s.
- The environment of a job against that of its caller: `PUEUE_GROUP` and `PUEUE_WORKER_ID` are
  added. With `umask 077`, `ulimit -n 100` and `nice -n 5` on the caller, the job had 0022, 61440
  and 0. [daemon](../features/daemon.md) says so of the daemon, and nothing says it of jobs.
- `qrun run -- A=1 sh -c 'echo $A'` prints 1: the line is run by `sh`.
- With the `.log` moved away and the `.json` in place, `wait` answers `task 2 is gone`, exit 125.
  [log](../features/log.md) describes only the opposite case.

## 4. Put right

- README and [run](../features/run.md): the path in the example of a result line had the form from
  before the UTC names (`20261218-211500-12.log`).
- README: after `run` is killed, the task stays queued "or running".
- README, block for agents: "running the same command twice attaches to the first" is true only while
  the first is queued or running. After that the job runs again.
- [Architecture](../architecture.md): "every line qrun itself writes starts with `qrun:`" is not true
  of the id, the table, the JSON and the path. Usage errors, which start with `error:`, are item 1 of
  `2026-12-24-small-cli-faults.md`.

## What held

- The table, the JSON fields, the cut at 8, 28 and 60 characters, and the repeat line of `status`.
- `run`: headers for no output, 1 line, several and a cut tail; `--tail 0`; exit 127; a missing
  directory; colour only on a terminal and not with `NO_COLOR`.
- `cancel` of a running job: its `wait` ends with 137 and the output so far. Unknown ids: 125 for
  `wait`, `log` and `cancel`.
- Groups: a limit of 2 from the file let two jobs run, and the third was queued.
- `kill` of the daemon as the README gives it: the running job ended, and the queued one ran after the
  next command.
- Saved files: the names, the JSON, and pruning after 7 days (46 files with an old date went when the
  next task was collected).
- `qrun daemon` beside a running one: one line after 5.0 s, exit 125.
- The open-files limit of a job was `kern.maxfilesperproc` (61440).
