# Four faults of pueue 4.0.5 reach qrun's users, and no newer version fixes them

Date 2026-12-24. Track: job queues. The question: which known or visible faults of the
pueue version built into qrun can hang the queue, lose or double a job, let jobs overlap,
or report a wrong result, and how do other queues avoid them?

## Answer

| | What happens | "Must never happen" | Goes to |
|---|---|---|---|
| 1 | A job that reads its input waits for ever and holds its group | - (the queue stops) | new ticket |
| 2 | When the queue file cannot be written, a job that passed is reported as killed, other running jobs are killed, and a refused `submit` runs anyway | wrong exit code, doubled job | new ticket |
| 3 | The daemon panics when it cannot create a job's log file, and running jobs live on | overlap | the crash ticket |
| 4 | A queue file that cannot be read is replaced by an empty queue | lost job | the upgrade ticket |
| 5 | A process that a finished job left behind runs on beside the next job | open: the docs do not say | idea |

4.0.5 (2026-11-18) is the newest release, and `main` has no commit after it
([compare](https://github.com/Nukesor/pueue/compare/v4.0.5...main)), so there is nothing
to upgrade to.

## How this was found

- pueue's changelog, its open issues and the 100 most recently updated closed ones, and the source
  of the crate `pueue` 4.0.5.
- Runs on macOS (Darwin 27.2.0) with a release build of qrun at `252119e` and a private
  `QRUN_HOME` for each. A full disk was not provoked: a file or folder without write
  permission stood in for it.
- The source of [nq](https://github.com/leahneukirchen/nq/blob/master/nq.c),
  [task-spooler](https://github.com/justanhduc/task-spooler/blob/master/execute.c) (the
  fork by justanhduc) and
  [flock](https://github.com/util-linux/util-linux/blob/master/sys-utils/flock.1.adoc).
  They were read, not run. GNU `sem` was not studied.

## 1. A job that reads its input never ends

pueue gives each job a pipe as its input and keeps the other end open, for `pueue send`
(`process_handler/spawn.rs`, `Stdio::piped()`). qrun has no such command, so nothing ever
arrives and the input never ends.

- `qrun run -- cat < /dev/null` was still running after 6 s, and the job behind it was
  still queued, until `qrun cancel`.
- `qrun submit -- rg -l hello` hung the same way: given no path and a pipe as input,
  ripgrep searches the input. An agent types exactly this.
- The caller's own input never reaches the job either. No doc says so.

nq gives the job `/dev/null` when its own input is a terminal. task-spooler gives a
background job a pipe that is already closed (`create_closed_read_on`). Both end at once.

**A fix that works:** pueue's setting `daemon.shell_command`. With
`[sh, -c, 'exec </dev/null; {{ pueue_command_string }}']` in the config of a private
`pueued` 4.0.5, `cat` ended at once with success, `sh -c 'echo a; exit 3'` gave
`Failed(3)`, and the command shown by `status` was unchanged (so dedupe is not affected).

## 2. The queue file cannot be written

pueue writes `state.json` at every change, through `state.json.partial`. To provoke the
failure: `touch daemon/state.json.partial; chmod 000 daemon/state.json.partial`. In real
use a full disk should do it, which builds are good at.

**When a job ends** (`ok_or_shutdown!` in `finish.rs`): the daemon kills all running jobs
and ends. Task 0 was `sleep 12` in another group, task 1 was `sleep 3; echo passed; exit 0`:

```
qrun: the daemon is not available: the daemon failed: Failed to save state on startup.: ...   (wait 1, exit 2)
        -- the file made writable again --
qrun: task 0 killed (exit 137), waited 0.3s, ran 3.6s, log ...
passed
qrun: task 1 killed (exit 137), waited 0.2s, ran 3.6s, log ...
```

Task 1 passed. The file on disk still called it running, and a new daemon takes every
running task for killed.

**When a job is added** (`add.rs`): the task is put in the queue first and saved second.
`submit` printed `Failed to save state. This is a bug: ...`, exit 125, and no id. The job
was in the queue all the same, and ran. (Provoked by a folder in the place of
`state.json.partial`.) An agent that then submits it again once it has finished runs it
twice.

## 3. A panic leaves jobs running

`spawn_process` panics when it cannot create `task_logs/ID.log`. pueue's panic hook
removes `pueue.pid` and the socket and exits 1; it does not end the jobs. With
`chmod 500 daemon/task_logs`, job 0 (`sleep 20`) running in group `long` and a new job
submitted to `heavy`:

- the daemon was gone, and job 0 went on with process 1 as its parent;
- the next command started a daemon, `wait 0` said `killed (exit 137)`, and a new job in
  `long` ran while job 0 was still there: an overlap past the limit of 1.

This is the crash that `2026-12-24-daemon-crash-overlap.md` is about, reached without
`kill -9`. A fix that relies on `pueue.pid` being left behind would miss it.

## 4. The queue file cannot be read

`daemon::run` then logs `Using clean state instead` and goes on with an empty queue. With
`state.json` cut to 0 bytes after a `kill -9`: `status` said `queue empty`, exit 0, and a
`wait` on the queued job said `task 1 is gone`, exit 125. The file is not synced to disk
before it is renamed (`state.rs`, `save`), so a power cut may leave it like this.

A new pueue with another file format does the same. It happened between 3.x and 4.0, and
a user lost a queue ([#635](https://github.com/Nukesor/pueue/issues/635)). qrun picks the
version, so qrun would be doing this to its users.

## 5. What a finished job leaves behind

A job is over when its first process ends. `bg.sh` starts a child for 5 s and exits:

```
13:22:52.297 first: main process ends
13:22:54.417 second job starts
13:22:55.440 second job ends
13:22:57.318 first: child ends
```

Both jobs were in `heavy`, limit 1. A test script that leaves a server or a watcher behind
therefore disturbs the benchmark after it. `cancel` does end such a child.

- task-spooler does the same as pueue: it waits for the first process only.
- `flock` is the opposite by default: children inherit the lock and hold it. The manual
  offers `--close` for a child "which should not be holding the lock".
- nq is like `flock`: the locked file is the job's output, so the next job waits until
  every process that holds that output has ended.

It also matters for the crash fix. If every job inherits a lock from the daemon, a process
left behind by a job that ended well holds it too (this follows from the above and from
the [proof](2026-12-24-built-in-daemon-proof.md); it was not run). After a crash the next
daemon would wait for that process, perhaps for ever.

## Looked at, and no work for qrun

- [#690](https://github.com/Nukesor/pueue/issues/690), the daemon hangs when a job ends,
  with the open fix [#691](https://github.com/Nukesor/pueue/pull/691): Windows only.
- [#657](https://github.com/Nukesor/pueue/issues/657), slow with thousands of tasks: every
  status question sends all of them. qrun removes a task once it is collected. Tasks that
  nobody collects stay (spec research, edge case 14).
- [#669](https://github.com/Nukesor/pueue/issues/669), the search for a maintainer: the
  author still promises bug fixes, dependency updates and releases, and will not review
  other people's changes or take new features. The issue has no comments.
