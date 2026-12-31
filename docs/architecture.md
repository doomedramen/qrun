# Architecture

## Stack

- Rust, edition 2021, Rust 1.89 or newer. One binary crate `qrun` with a library
  (`src/lib.rs`) so the parts can be unit-tested. The library is no public interface, and its first doc comment
  says so ([decision](decisions/2026-12-26-how-the-first-release-is-made.md), 7).
- `clap` (CLI parsing, with `derive`), `serde_json`, `toml`, `chrono`, `libc` (calls to the system), `unicode-width` (how many columns a
  character takes in the table of `status`).
- [pueue](https://github.com/Nukesor/pueue), built in: the crates `pueue` (its daemon)
  and `pueue-lib` (its client and message types), both pinned to an exact version.
- `tracing` and `tracing-subscriber`, in the versions that pueue uses, write the daemon's log and follow it.
- `tokio` runs the daemon only. The commands use the blocking client.
- `socket2` connects them to the daemon with a time limit, which the standard library cannot. tokio uses it too.

## Main idea

pueue owns the queue and the running of jobs. qrun is a thin layer around it: it runs
pueue's daemon from its own binary, privately, and talks to it over a Unix socket. qrun
itself stores only finished logs and results, a lock file, the last task id, what the
last `status` call showed, and small files about each task: its processes, who waits for it, and its project
([where data lives](#where-data-lives)).

## Parts

| File | Holds |
|---|---|
| `src/main.rs` | The clap CLI: parses arguments, calls one function, for most commands in `cmd`, and exits with its code. Also keeps a usage error short. |
| `src/instructions.md` | The block for agents that `qrun instructions` prints, built into the program ([instructions](features/instructions.md)). |
| `src/cmd.rs` | The commands (`run`, `submit`, `wait`, `status`, `log`, `cancel`), dedupe, saving results, pruning, the printed report. |
| `src/daemon.rs` | The built-in daemon: the hidden command `qrun daemon` that runs it, its config, starting it on demand, and its end when it is idle ([daemon](features/daemon.md)). |
| `src/jobs.rs` | The process group that each job records, ending what a finished job has left running before the next one starts, and ending the jobs that a dead daemon left running ([daemon](features/daemon.md), "What a job leaves running" and "After a crash"). Also keeps a queue file that cannot be read ("After an upgrade"). |
| `src/place.rs` | Where a daemon on Linux runs, for commands and daemons in other containers and sandboxes: whether a folder is the same one there, also for a job that is still queued when the next daemon starts, what a command asks the daemon by a pipe, and whether something of a daemon that died still lives ([daemon](features/daemon.md), "Containers and sandboxes that share a queue"). |
| `src/tree.rs` | Which processes belong to a job, and ending them without missing one or hitting another ([daemon](features/daemon.md), "The processes of a job"). Used by `cancel`, when a job has finished, by a daemon that stops, and after a crash. |
| `src/results.rs` | The daemon's log, which also tells when a job has ended and what it left is to be ended (`jobs.rs`), and in it the results that pueue cannot save in its queue, noted for the next daemon ([daemon](features/daemon.md), "When the queue cannot be saved"). |
| `src/input.rs` | Whether something waits in the input of a `run` or `submit`, which the job would not get ([run](features/run.md), "Standard input"). |
| `src/deadlock.rs` | Which job waits for which task, and whether one more wait would close a circle ([inside a job](#inside-a-job)). |
| `src/holders.rs` | The jobs that hold a place while a command runs inside them ([inside a job](#inside-a-job)). |
| `src/launch.rs` | Launching the daemon through launchd, systemd or as a detached process, for which the hidden command `qrun detach-daemon` is the parent while it starts. |
| `src/lost.rs` | Finding a daemon on Linux whose directory or files were deleted or moved while it runs ([daemon](features/daemon.md), "How it is launched"), or that still knows the home folder of a user whom the user database does not know any more ("Starting"). |
| `src/owner.rs` | Whether the folders of the queue belong to another user, and the line that refuses them ([daemon](features/daemon.md), "Starting"). |
| `src/sandbox.rs` | Whether a sandbox is the reason for a permission error, and the line that says so ([daemon](features/daemon.md), "Errors"). Whether a sandbox kills a daemon that is started in it, and when. |
| `src/project.rs` | Which project a task belongs to ([which project](#which-project-a-task-belongs-to)). |
| `src/pueue.rs` | `Client`: sends typed messages to the daemon and turns its answers into `Task`, `State`, `Outcome`. Every request has its own connection and a time limit. Also the `Error` type and its exit code. |
| `src/config.rs` | Group limits from the config file, the paths, and the home folder of the user. |
| `src/fmt.rs` | Durations, texts without control characters, and texts cut to the columns of the status table, at the end or at the start. |
| `src/tail.rs` | The end of a log as `run` and `wait` print it: which lines, how much of each, and the header. |
| `src/out.rs` | Writes to stdout and stderr, to the second without control characters, where a reader that went away is not an error ("Exit codes" below). |
| `src/quote.rs` | Shell-quotes an argument list into one command line. |
| `src/stopped.rs` | The line of a `run` or `wait` that a signal stops, and its end by that signal ([run](features/run.md), "When it is stopped"). |
| `src/waited.rs` | Whether somebody waited for a task and nobody does now ([who waits](#who-waits-for-a-task)). |
| `src/watch.rs` | `status --watch`: who may, what fits into the window, drawing it, and whether a daemon still runs that cannot be reached ([status](features/status.md), "Watching"). |
| `src/status_last.rs` | What `status` showed last: its file, and whether a call only repeats it. |
| `tests/integration.rs` | End-to-end tests. |
| `scripts/q` | Queues the heavy commands of this project's own loop ([dogfooding](#dogfooding)). Not part of the tool. |
| `tests/q.rs` | Tests of `scripts/q`. |
| `tests/docs.rs` | Checks that the tests named in the feature docs exist, and that the README shows the block of `qrun instructions`. |
| `scripts/overlap-demo.sh` | Shows what qrun is for: two benchmark runs at the same moment, first directly, where they overlap and take about twice as long, then through a qrun daemon of its own, where they do not. Evidence for the milestone reviews, not a test. It loads every core for about 20 seconds, so the loop runs it through `scripts/q`. |
| `scripts/licences` | Writes the licence texts that go along with a binary ([licences](#licences)). |
| `scripts/licence-notices.awk` | Finds the notices in source files, for `scripts/licences`. |
| `scripts/licence-texts/` | The texts that `scripts/licences` cannot find in the crates or in the Rust toolchain, and `looked-at.txt`, the notices in source files that somebody has read. |
| `tests/licences.rs` | Tests of `scripts/licences`. |
| `scripts/install.sh` | The pattern of the [install script](#the-install-script). |
| `tests/install.rs` | Tests of it. |
| `scripts/release` | The steps of the [release workflow](#the-release-workflow). |
| `tests/release.rs` | Tests of its draft. |
| `tests/unload.rs` | Checks that `scripts/overlap-demo.sh` and `scripts/release` unload only their own daemon, and that no file calls `launchctl bootout` without a check: with an empty label it ends the user's login session. |
| `scripts/install-cargo-deny` | Downloads `cargo-deny`, with a fixed version and checksum, for the workflows. |
| `deny.toml` | The licences that a dependency may have, and the known notices about dependencies that are accepted. |
| `scripts/ci` | Tells a run on GitHub that is red for want of a machine from one with a failed check, and repeats the first kind ([a red run](#a-red-run)). |
| `tests/ci.rs` | Tests of it, with a stand-in for `gh`. |
| `.github/workflows/ci.yml` | The checks on GitHub ([CI](#ci)). |
| `.github/workflows/repeat.yml` | Starts jobs again that got no machine ([a red run](#a-red-run)). |
| `.github/workflows/release.yml` | Builds, tries and drafts a release ([release workflow](#the-release-workflow)). |

## How a job flows

1. `queue` (used by `run` and `submit`) resolves the directory, shell-quotes the
   arguments into one line, and finds the project.
2. It takes the lock, so that two qrun processes cannot
   both start a daemon, or both miss each other's task and queue a duplicate. The lock is two exclusive file locks, always taken in
   this order: on the lock file in the cache, which an older qrun knows too, and on the daemon's directory, which is still the same one when a cache is
   cleared and the next command makes a new lock file. A directory that cannot be opened or locked is left out
   ([decision](decisions/2026-12-29-commands-lock-the-daemons-directory-too.md)). The other
   commands take it when the daemon has to be started or a group to be resumed, and while
   they collect or cancel a task or copy its output. A daemon that ends itself because it is idle
   takes it before its last look at its tasks and keeps it until its end, so that no job is queued
   in between (`end_when_idle` in `src/daemon.rs`). A `run` or `wait` that had to start the daemon again keeps it until it has
   looked at its task: the daemon could otherwise end itself before that look, and so could the next one.
   Under the lock `queue` reads the config; a bad one ends the command before anything is queued.
3. It starts the daemon if it is not running, waits until it answers, and resumes paused
   groups, each with its limit from the config.
4. It gives the group the limit of the config, and creates it if missing (see
   [groups](features/groups.md); a paused group gets its limit before step 3 resumes it).
   Then it looks for an identical live task (see dedupe in [run](features/run.md)). If
   there is none, it adds the task with the caller's directory and environment, and a label
   that holds the task's id (see "Task identity") and a mark by which it finds its own task
   again if the daemon goes away before it answers.
5. `wait_for` asks the daemon for its tasks, with a pause of 250 ms between two questions,
   until the task is done.
6. `finalize`, under the lock again, makes the daemon's file with the output the saved log, writes a JSON result file
   beside it, removes the task from the daemon, and
   prunes ([log](features/log.md), "Pruning"): old saved files, and old finished tasks in the daemon.
   - The log is a clone of that file (macOS), or the file itself is moved (Linux, if nobody has it open for writing). Where
     that cannot be done, and for a job that still runs, it is a copy, byte for byte
     ([decision](decisions/2026-12-29-a-log-that-cannot-be-saved-hides-no-result.md)).
   - A copy or a clone is made beside the log as `.part` and then renamed, so that a process that reads an
     earlier copy keeps it whole.
   - If the log or the result cannot be saved, the task stays in the daemon, and `Finished` says so in `unsaved`: the result is
     reported all the same.
7. `report` prints the header, the tail and the result line, and returns the job's
   exit code.

A step that fails because the daemon went away under it is repeated on a new daemon
(`retry` in `src/cmd.rs`), so every step has to be one that can be repeated.

## Task identity

The id of a task is a number of qrun's own. It is what every command prints and takes, and
what the saved files are named by. pueue has ids too, but gives one again once its task was
removed, so qrun uses those only in its requests to the daemon
([decision](decisions/2026-12-24-task-numbers-from-a-counter.md)).

- `queue` picks the number under the lock, just before it adds the task: one more than the
  highest of the number in `last-id`, the ids of the live tasks, and the ids in the names of
  the saved files. It writes the number to `last-id` before the task is added; if it cannot,
  nothing is queued: one line, exit 125, and the file keeps the number it had. The first number is 0.
- The number is written over the old one, in the same file. Emptying the file first would lose the number on a
  full disk. A new file in its place would need the right to create one, and would belong to whoever queued
  last (root, for example), so that another version, which writes into the file, could not any more.
- So an id never comes to mean another task, also after the daemon was restarted, the cache
  was cleared, or the daemon's directory was deleted. Only when a result and `last-id` are
  both gone can its id come back, and never while a task with that id is live.
- One way is left in which two tasks can share an id: `pueue restart`, with a client of pueue, on a finished
  job that nobody has collected. It queues a new task with a copy of the label.
- The number is the first word of the task's label in pueue, which pueue keeps with the
  queue. The rest of the label is a mark by which `queue` finds its own task again. It starts
  with `qrun-`; without that, a number in a label is not an id.
- A task without such a label (added by another program, or by a qrun from before this) goes
  by 1000000000 plus its id in pueue, so it never shares an id with a job of qrun
  ([decision](decisions/2026-12-24-ids-of-tasks-qrun-did-not-queue.md)). pueue gives such an
  id again, so the promise above is not made for these tasks.
- When the daemon refuses to remove or kill a task, the error names the task by this id. The
  daemon's own reason is left out, because it names the task by pueue's.

`run` and `wait` also remember the creation time of the task they have seen, and never report
a saved result with another one.

## Inside a job

`queue` gives every task the variable `QRUN_HOLDERS`: a JSON list of the jobs that it was queued from,
and itself last, each as `[directory of the daemon, label of the task]`. By it, `run` and `wait` know
which groups they must not wait for ([run](features/run.md), "Inside a job").

- Whether such a job is unfinished, and its id and group, come from the daemon. The label is never
  given twice, not even after the daemon's directory was deleted.
- The list names jobs of every `QRUN_HOME` on the way, because a job of another one can call the first
  again. Each command looks only at those of its own daemon.
- Jobs of its own daemon that have ended are left out of the list of a new task, so the list does not
  grow for ever in a job that queues its own successor.
- The commands set and read the variable; the daemon only hands it on. So it works with a daemon of an
  older qrun.

Jobs that wait for each other ([run](features/run.md), "Two jobs that wait for each other") are found by
a file for each `run` and `wait` that goes on inside a job: `waits/JOB-TASK-PID`, with the ids of both.

- The process that waits keeps its file locked, and the system ends the lock however the process ends. A
  file that is not locked counts for nothing, and whoever finds it deletes it.
- Files are made and looked at under the lock of qrun, so of two waits that would close a circle together
  the later one sees the earlier.
- `cancel` reads them before it kills the job, under the same lock, to name the jobs that are left
  ([cancel](features/cancel.md)).
- A wait is refused if, with this job standing still, its task could not end, and could otherwise. A
  running job can end if every task that it waits for can. A queued one can if fewer running jobs of its
  group than the limit stand still; what it will wait for once it runs is checked then.

## Who waits for a task

For [the mark](features/status.md#the-mark) in `status`, each task that `run` or `submit` queues has a file `waited/ID`, named by its id.

- `run` and `submit` make it, empty, before the daemon gets the task. So a wait cannot come before it, and a task without a file
  is one of an older qrun, or one that qrun did not queue.
- Each `run` and `wait` holds a shared lock of `fcntl` on it as long as it waits, and only then writes `waited` into it if it is empty. Where
  it may only read, it still has the lock. If it cannot have the lock, it deletes the file; where it may do neither, an older mark stays.
- The system ends the lock with the process, however that ends. A wait that ends by itself deletes the file: the task has
  ended, or the caller was told of an error.
- So a file that is not empty and has no lock means that each wait was stopped. `status` looks after it has the
  list of tasks, and asks for a lock with `F_GETLK`, which takes none. Any error means no mark.
- `cancel` deletes the file too. Whoever collects a task deletes the files of all tasks that the daemon no longer has, under the lock of
  qrun: those that were pruned, and those that an older qrun has collected.
- The check for jobs that wait for each other reads only `waits/`, not these files.

Tests in `tests/integration.rs`: `what_is_known_about_waits_goes_with_the_task`, and those under "The mark" in [status](features/status.md). That an
older qrun leaves these files alone was tried by hand.

## Which project a task belongs to

For [the project](features/status.md#the-project) in `status`, a task that is in a git repository has a file `projects/ID`, a JSON object with
`name` (of the project), `checkout` (the folder of the repository or of the worktree) and `worktree` (whether it is a linked one).

- `run` and `submit` find it before they take the lock of qrun, because a disk can be slow, and write the file before the daemon
  gets the task. They have looked at the directory by then anyway, so a dead network drive that it is on has held them up already. But a file
  `.git` can lead to another drive: if that one does not answer, `run` and `submit` hang here, before anything is queued. They hold no lock
  then, so no other command waits for them. One that attaches writes the file too, for a task of an older qrun.
- They look for `.git` in the directory and in each one above on the same file system, as git does. A `.git` that is a
  folder with a `HEAD` is that of the repository itself. One that is a file leads to a worktree's own folder, and `commondir` in that to
  the repository: the project is the folder that holds it, if its name begins with a dot (`.git`, `.bare`), or itself without `.git` at the end
  (`shop.git`). Without a `commondir` it is a repository that keeps its `.git` elsewhere, or, if that is below the folder `modules` of another git folder, a submodule, and
  then the repository around it counts.
- `status` reads only these files. `--watch` reads each once.
- They are deleted with those in `waited/`: by `cancel`, and by whoever collects a task.

## Two versions at once

An installed qrun and a newer one can use the same daemon at the same time, and either may have
started it ([daemon](features/daemon.md), "After an upgrade"). So what they share keeps its meaning from one version to the next. A new field or file must be
one that an older qrun can ignore. `scripts/release two-versions OLD NEW` tries two of them on one queue ([when](releasing.md#a-later-version)).

| What stays as it is | Who depends on it |
|---|---|
| **Places.** `~/.cache/qrun`, `~/.local/state/qrun`, and in `QRUN_HOME` `daemon/` and `logs/` | everything: another place is a second queue |
| `~/.config/qrun/config.toml`: every value in `[groups]` is a whole number from 1 on | an older command ends with 125 otherwise. An option for a group needs a table of its own: unknown tables and names are ignored |
| **Taking turns.** The lock file and the lock on the daemon's directory. A qrun from before 2026-12-29 does not know the second, so the lock file is still taken, and first | whoever queues a job, and the daemon that wants to end |
| `last-id`, which every command that queues a job writes while it holds the lock | the next number. The daemon also sees by it whether a job came between two looks, before it ends as idle (`end_when_idle` in `src/daemon.rs`) |
| `daemon.lock` with the process id in it | who the living daemon is, and whether there is one |
| **The daemon's folder.** `socket` and `shared_secret` | every command, to reach the daemon |
| `state.json`, by that name. A new pueue version must read the queue file of the one before it | the next daemon, whichever version starts it |
| `task_logs/ID.log` | commands read the output of a job from the file (`output` in `src/pueue.rs`). On Linux the locks on these files say what still lives of a job |
| `pueue.pid`: still there when a daemon starts, it means that the one before was killed | the next daemon (`run` in `src/daemon.rs`) |
| `session`: the daemon's process id and `inside` or `outside` (macOS) | `run` and `submit` say by it that jobs cannot use the login session, and that the daemon ends after 20 seconds without a job (`OUTSIDE_LIMIT`). So a daemon that writes `outside` has to do that. Without the file they ask launchd and say 10 minutes |
| Lines in `daemon.log` that begin with `qrun: ` and `qrun note: ` | the command that starts a daemon prints them, and can be older than the daemon |
| `waits/`: names. `waited/`: names, contents and locks. `projects/`: names and contents | the commands |
| `jobs/`: the names of the folders (`DirName` in `src/jobs.rs`) and the names and contents of the records | the next daemon, which leaves the jobs running if it does not know the name of the one before, and `cancel`, which reads the records of the running daemon. That removes the record of a job that has ended |
| On Linux in there: `place`, `folder`, `folder.ID`, `answer.folder.ID`, `locks`, `cancel`, `cancel.PGID` (`src/place.rs`, `end_on_request` in `src/jobs.rs`) | commands and daemons in another container or sandbox. Without `folder` a command takes the daemon for one that has the same files |
| **A job.** The form of a task's label | its number, and that qrun queued it |
| The variable `QRUN_HOLDERS` | commands in a job, to refuse a wait that would close a circle |
| The variable `QRUN_FOLDER` (Linux): a JSON list of path, container, start of the machine, disk, path on the disk, and time (`to_json` in `src/place.rs`). A new entry goes to the end | a daemon that takes over the queue refuses the job if the folder is another one now. It is the variable of the job that was queued, by whichever version. One that it cannot read, or that is for another path, counts as none |
| The two lines of a job that could not be recorded (`not_recorded` in `src/jobs.rs`) | the commands, which know such a job by them |
| **Saved files.** Names and fields | `wait` and `log` of every version, and pruning, which goes by the whole name |
| **Starting a daemon.** The launchd label, and the command line `qrun daemon` with its `HOME` and `QRUN_HOME`, the mark `QRUN_HOME_OF_USER` and, on Linux, `QRUN_DAEMON_DIR` (`src/lost.rs`) | on Linux a daemon whose files are gone is found by them |
| The name of the program is `qrun` or begins with `qrun-` | the same (`is_daemon` in `src/lost.rs`) |
| The working directory of the daemon is its folder | the same, and it keeps a daemon out of a folder that takes the place of its own |
| The command line `qrun detach-daemon` and the lines that it prints, and `qrun ` at the beginning of what `qrun --version` prints | a wait on Linux can start the qrun that has taken its place (`src/launch.rs`) |

`SPOKEN` in `src/pueue.rs` lists the versions of `pueue-lib` whose daemon a command talks to; whoever moves the pin decides which older ones stay in it. An older
command refuses a daemon with a number that it does not know.

May change freely: `status-last` (one that cannot be read counts as none), `pueue.yml` and `launchd.plist`, which every start writes anew, and how long a daemon inside the login
session stays idle, since each one ends by its own limit.

A qrun from before 2026-12-24 finds the queue by `HOME`. It shares the daemon of a newer one unless its `HOME` is not the user's folder in the user database; then it has a queue of its
own. An older command may still delete the `daemon.log` of a daemon that is alive but does not answer; the log is there again with the next daemon.

## Where data lives

`~` in this table is the user's home folder in the user database (`getpwuid`), not `HOME`, so that every
command of a user finds the same queue, lock, limits and results
([decision](decisions/2026-12-24-the-user-names-the-queue.md)). `HOME` counts only where the user has no
entry there, or one whose folder does not exist or is neither owned by the user nor writable for them. `user_home` in `src/config.rs` makes that choice. The
static Linux build reads `/etc/passwd` itself and asks the program `getent` for a user who is not in it, because its C library, musl, knows no directory service. Without an
answer it does not go on ([decision](decisions/2026-12-27-the-static-build-asks-getent.md)). On Linux a running daemon stands in for an entry that
is gone, as while a directory service is off ([decision](decisions/2026-12-27-a-daemon-remembers-the-users-home.md)). In the
table of `status`, `~` is the caller's `HOME`, as in the caller's shell.

| Path | Holds |
|---|---|
| `~/.config/qrun/config.toml` | Group limits. `QRUN_CONFIG` names another file. |
| `~/.cache/qrun/logs/` | `YYYYMMDD-HHMMSS.UUUUUUZ-ID.log` (full output) and `.json` (result) per collected task; only `.json` for one that was cancelled before it ran or could not be started. Pruned after 7 days, by the whole name; other files in it stay. Mode 0700 if qrun made the folder ([log](features/log.md), "Saved files"). |
| `~/.cache/qrun/status-last` | The tasks and states the last printed `status` table showed, and when (see [status](features/status.md)). |
| `~/.cache/qrun/lock` | The lock file. Mode 0600, or another user could hold it; an older one gets that mode at its next use. It may be deleted at any time, except while a qrun from before 2026-12-29 is at work: newer ones lock the daemon's directory too. |
| `~/.local/state/qrun/` | The daemon's own files: its config (written by qrun at each start), the queue, the output of live tasks, the socket and its secret, the process id, `launchd.plist` (on macOS, the definition launchd holds), `daemon.lock` (held by the daemon while it lives, with its process id in it), `session` (on macOS, whether the daemon is inside the login session, with its process id), `jobs/` (the process groups of its jobs, and results that the queue lacks), `last-id` (the id of the newest task, written by the commands), `waits/` (the waits that go on inside jobs, written by the commands), `waited/` (a file for each unfinished or uncollected task, by which `status` knows whether its waits were stopped, written by the commands), `projects/` (a file for each such task that belongs to a project, for `status`, written by the commands), and `daemon.log` (started afresh by a new daemon when it is over 1 MB; no command deletes or empties it). Mode 0700. Not in the cache, so that clearing a cache cannot lose a queue. |

A `~/.cache/qrun/` or `QRUN_HOME` that qrun makes has mode 0700. If it or the daemon's folder belongs to another user, no command uses it
([decision](decisions/2026-12-29-no-folder-of-another-user.md)).

With `QRUN_HOME` set, everything but the config file lives under it: `logs/`,
`status-last`, `lock`, and the daemon's files in `daemon/`. That can be a folder with files of somebody else. So what qrun finds by listing `logs/`,
`waits/`, `waited/` or `projects/` it deletes only if the whole name is one that it gives
([decision](decisions/2026-12-29-only-files-with-a-name-of-qrun-are-deleted.md)). In `jobs/` a new daemon takes only a folder
with such a name, or with one that an earlier qrun gave, for that of an earlier daemon, ends its jobs and deletes it
([decision](decisions/2026-12-30-only-folders-with-a-name-of-a-daemon-are-taken-over.md)). `QRUN_GROUP` sets the
default group. Each of `QRUN_CONFIG`, `QRUN_HOME` and `QRUN_GROUP` counts as not set when it is empty.
`GEMINI_CLI`, which Gemini CLI sets to `1`, changes what [run](features/run.md) and [status](features/status.md) print
("Under Gemini CLI" there).

## Exit codes

- The job's own exit code, for `run` and `wait`.
- `125`: an error of qrun itself, a usage error included, or a job that could not be started or whose own code got lost
  ([log](features/log.md), "Result words"). Also if the daemon cannot be started or reached, or the static Linux build cannot look
  up whose queue it is: one line with the reason is printed ([decision](decisions/2026-12-29-exit-125-when-the-queue-cannot-be-reached.md)).
  Shown by `only_a_job_ends_with_2`.
- `130`: the task was cancelled while queued (see [cancel](features/cancel.md)).
- No code, but the signal, for a `run` or `wait` that SIGTERM, SIGINT or SIGHUP stops: a shell sees 143, 130 or 129
  ([run](features/run.md), "When it is stopped").
- A reader that goes away (`| head`) changes nothing: no message, and the exit code is the one
  the command would have had. Any other failure to write is one line on stderr; `run` and
  `wait` then still exit with the job's code, the other commands with 125. What the command did
  stands: a `submit` that exits with 125 because of its note has queued the job and printed the id.
  Whether the line about a kept queue file ([daemon](features/daemon.md), "After an upgrade") can be
  written changes no exit code, and neither does the line of `log` about a job that has not ended.
  Shown by `run_and_wait_keep_the_exit_code_when_stdout_is_closed`, `a_closed_stderr_ends_no_command`,
  `the_other_commands_say_nothing_when_stdout_is_closed`, `output_that_cannot_be_written_is_one_line`,
  `a_note_that_cannot_be_written_loses_no_answer` and `log_says_that_a_job_has_not_ended`.
- Every message of qrun starts with `qrun:`, except usage errors. Their text is clap's, with the
  arguments cut and one tip left out ([run](features/run.md), "Errors"). The bare answers do not: the id of `submit`, the block of `instructions`, the
  table and JSON of `status`, the path of `log`. Errors, the notes of `run`, `wait` and
  `submit`, the line of a stopped `run` or `wait`, the line of `log` about a job that has not ended ([log](features/log.md)), and the line about a `HOME` of another user ([daemon](features/daemon.md), "Starting") go to stderr. What a command was asked for goes to stdout: the report of
  `run` and `wait`, the output of `status` (also `queue empty` and the repeat line),
  the path or log of `log`, and `cancelled task ID` or `had already ended`, with the jobs that are left.

## Testing

Each integration test has its own `QRUN_HOME`, and with it its own daemon, which it
stops at the end, also when it fails. No test starts qrun without `QRUN_HOME`, also not with another
`HOME`: it would reach the queue of whoever runs the tests. What happens without it is unit-tested in
`src/config.rs`, on paths alone. On macOS it also unloads its launchd job. There
`cargo test` has to run outside an agent's sandbox, because launchd refuses a sandboxed
caller. No test uses the machine's pueue or qrun daemon. None is skipped, but the tests of what a macOS sandbox
blocks test nothing when they run inside a sandbox themselves, and say so. Nor does
`a_lock_of_somebody_else_in_a_sticky_folder_is_no_sandbox` on Linux unless it runs as root, which the CI
does not: run it in a container. Nor does `a_lost_daemon_of_another_container_is_in_nobodys_way` where the user may
not make a mount namespace.

`cargo test` needs `git` (`tests/integration.rs`, `tests/q.rs`, `tests/release.rs`), `jq` (`tests/licences.rs`, `tests/release.rs`), `shasum` (these two,
`tests/install.rs` and `tests/unload.rs`), `perl` (`tests/integration.rs`, `tests/unload.rs`) and `curl` (`tests/install.rs`). macOS and the runners of GitHub have them. On Ubuntu and Debian
the packages are `git`, `jq`, `curl` and `perl`, which has `shasum` too.

### CI

`.github/workflows/ci.yml` runs on GitHub on each push to `main`, on pull requests, and by hand
(`gh workflow run ci.yml`). A push to `main` ends the unfinished run of the push before it, which GitHub then shows as cancelled. No push ends a run
by hand, for a pull request, or one that was started again. Its jobs:

- `macOS`, `Linux with a systemd user manager` and `Linux without a systemd user manager` run the
  `build`, `test` and `lint` commands of `.loop/config.toml`. The workflow repeats them word for word,
  so a change to one is made in both files. Each job first fails if it runs as root, and each Linux
  job if it does not have the case it is named after.
- `Oldest supported Rust` runs `cargo check` on Linux with the `rust-version` of `Cargo.toml`. That
  the macOS code calls nothing newer in the standard library is checked by clippy
  (`incompatible_msrv`).
- `The published crate` lists the files of [the package](#the-published-crate), fails if one is not expected there,
  if `LICENSE` is missing or if cargo warns about metadata, and builds the package from its own files.
- `Licences of the dependencies` runs `cargo-deny check licenses`, and `scripts/licences` for each of the
  four targets ([licences](#licences)), so a change of `Cargo.lock` that brings a new notice fails on the push with that change. On a push
  that is with a fixed version of Rust, whose own notices have been read. Started by hand, it takes the newest Rust, and also looks for
  [known security holes](#known-security-holes): a new Rust or a new hole does not turn `main` red without a change here.
  cargo-deny is a download with a fixed version and checksum (`scripts/install-cargo-deny`).

The systems and the Rust of the other jobs are the newest that GitHub offers (`macos-latest`,
`ubuntu-latest`), so a job can turn red without a change here. The queue is not used: each job has a
machine of its own.

An agent finds the run with `gh run list --branch main`, reads the result with `scripts/ci look ID` ([a red run](#a-red-run)), and what
failed with `gh run view ID --log-failed`.

### A red run

GitHub has too few Macs with Apple silicon. It looks for one for 15 minutes, then ends the job as cancelled, without a step, and the run is red
([numbers and sources](decisions/2026-12-30-a-job-without-a-machine-is-started-again.md)). `scripts/ci look ID` tells this from a failed check, for a run of
any workflow here. It prints a line for each job and ends with:

| Exit code | The run | What to do |
|---|---|---|
| 0 | every job passed or was skipped | nothing |
| 1 | a job is `failed`, or `stopped` by a newer push, a person or the time limit | `failed`: it is a fault, `gh run view ID --log-failed`. `stopped`: look at the newer run, or at the page of this one |
| 3 | only a machine was missing: `no machine` | nothing as long as it is repeated by itself, see below |
| 4 | goes on, and nothing has failed so far | wait |
| 2 | could not be read | |

`scripts/ci repeat ID` starts the jobs without a machine again. The other jobs keep their results. It does nothing if a check failed, so no failure is ever repeated until it
passes, and nothing if the workflow has a newer run of the same kind (push, pull request or by hand) for the same branch or tag. After eight tries in all it gives up and ends
with 3; `gh run rerun ID --failed` still goes on.

`.github/workflows/repeat.yml` does this by itself each time a run of `CI`, `Release` or `Try a release` ends, always as it is on `main`
([decision](decisions/2026-12-30-a-workflow-starts-the-jobs-without-a-machine-again.md)). Without a machine, eight tries take about two hours. If it gives up, its own run is red too.

### The release workflow

`.github/workflows/release.yml` builds the four released binaries and [their installer](#the-install-script), tries them, and puts them into a draft release
([decision](decisions/2026-12-26-how-the-first-release-is-made.md), 4 to 6). It publishes nothing and makes no tag.

| Started by | Draft |
|---|---|
| a tag `v*` that somebody pushes | yes |
| a push to `main` that changes the workflow, `scripts/release` or `scripts/install.sh`; by hand (`gh workflow run release.yml`), also on a tag | no. The files stay with the run: `gh run download ID` |

What a person does with it is in [Releasing](releasing.md).

Its jobs, each of which waits for the one before:

1. `Before the build`: the tag is the version in `Cargo.toml`, and there is no [known security hole](#known-security-holes).
2. One for each target, on a runner of that system and processor. It packs the archive, and with the `qrun` out of the
   archive it runs a job and `scripts/overlap-demo.sh`; on Linux it also runs a job in a container of Alpine, which has no glibc, and in one of
   Ubuntu 16.04, which has an old one. Then it keeps the archive with the run. On Linux the test suite follows, on a musl build of its own.
3. One for each of those four systems, which writes `install.sh` for the archives of the run and installs with it: for the first time, again
   while a job runs, with a wrong checksum and without a checksum program. On Linux it does so in containers of Alpine and Debian too. `install.sh`
   is then kept with the run.
4. `Draft release`, only for a pushed tag, with the files of the run, which are not made again.

**If GitHub has no Mac for a job**, the jobs that wait for it are skipped, `Draft release` among them, so there is no draft and nothing is public. The job
is started again by itself, so the human who pushed the tag waits. After eight tries it is `gh run rerun ID --failed`, up to 30 days after the push; the tag stays where it
is. Once all jobs have passed, the draft is made in the same run ([a red run](#a-red-run)). A Mac with Apple
silicon is needed twice, for the binary and for the installer. Between 16:00 and 20:00 UTC they are the hardest to get, so the tag is better pushed earlier in the day.

**The archives** are what the install script and tools such as `mise` rely on, so their names and what is in them stay as they are. For each `TARGET`
of `aarch64-apple-darwin`, `x86_64-apple-darwin`, `aarch64-unknown-linux-musl` and `x86_64-unknown-linux-musl`, a release has two files, and with `install.sh` nine in all:

- `qrun-VERSION-TARGET.tar.gz`, for example `qrun-0.2.0-aarch64-apple-darwin.tar.gz`. In it is one folder, `qrun-VERSION-TARGET`, with `qrun`,
  `LICENSE` and `THIRD-PARTY-LICENSES.txt` ([licences](#licences)). The files belong to user 0, so that they are root's when root unpacks them;
- the same name with `.sha256`: one line, for `sha256sum -c` or `shasum -a 256 -c` in the folder with the archive.

`VERSION` is the one in `Cargo.toml`, without the `v` of the tag.

**The draft** is made last, with all its files and the text of `scripts/release-notes.md`, in which `@VERSION@` becomes the version. Drafts of the same tag that are there already are deleted first, with any text that somebody
wrote into them. If an upload fails, the new one is deleted too. At the end the names and checksums that GitHub shows have to be those of the files. Nothing is
changed if a release of the tag is published, if the tag has moved to another commit since the run began, if an archive is missing or damaged, or if
`install.sh` is not the one for these archives. Two runs for one tag
take turns. A run that is stopped while it uploads can leave an incomplete draft, which the next run for the tag deletes.

**What it may do.** Only `Draft release` may write to the repository, and no secret is used but the token of the run. The actions are GitHub's own, each
named by its full commit, with the version behind it. There is no cache. The version of Rust stands in the workflow (`RUSTUP_TOOLCHAIN`). To raise it, change it there
and in `ci.yml`: the push runs both.

The steps are in `scripts/release`, whose header lists them. All but `draft` can be run by hand. `build` needs what [`scripts/licences`](#licences) needs, and the target
(`rustup target add TARGET`); build the Linux archives on Linux. `tests/release.rs` runs `draft` and `check-draft` with a stand-in for `gh`.

### Trying a release

`.github/workflows/try-release.yml` installs a release as a newcomer does, on fresh machines. It is started by hand only, and changes and publishes nothing:

| Started with | What it installs |
|---|---|
| `gh workflow run try-release.yml -f release=RUN`, the number of a green run of `Release` | the `install.sh` and archives of that run, and the crate packed from the same commit. The scripts are those of that commit too |
| `gh workflow run try-release.yml -f release=0.2.0`, a published version | the same from the public addresses, by the commands in the README. It fails if that version is not the newest |

It adds what the release workflow does not try: that one runs the demo with the `qrun` out of the archive, and tries the installer with a queue in a temporary folder. Here `qrun`
is found as a command, with the user's own folders and queue, on a Mac with Apple silicon and in a container:

- `install.sh on ...`: without Rust, in Debian (`scripts/release clean-install`). Then a job and `scripts/overlap-demo.sh`. On the Mac it also starts a `qrun` with the quarantine mark of a
  browser download and gives it a minute (`quarantine`). That step fails only if it could not try. Whether [installing](installing.md#a-download-with-a-browser-on-macos) fits what macOS did has to be
  read in its log. On 2026-12-31 the runner started the marked `qrun` within a second, although `spctl` rejected it. That does not show what a person at a screen sees.
- `cargo install on ...`: with `--locked` and then without, which takes the newest dependencies, in `rust:slim` (`clean-cargo`). After each a job and the demo. For a crate in a folder the step
  removes `Cargo.lock` before the second time, because cargo 1.101 keeps to it there even without `--locked`. The log has to say `Compiling` after both.
  Each has a build folder of its own, so it cannot pass without building.

These three steps of `scripts/release` install for the user and use the user's queue. So they refuse to run anywhere but on a runner of GitHub, or in a container that they start themselves:
`scripts/release clean-install FOLDER debian:stable-slim`.

### The install script

`install.sh` puts the released `qrun` for the system it runs on into `~/.local/bin`
([decision](decisions/2026-12-26-how-the-first-release-is-made.md), 2 and 3; [details](decisions/2026-12-27-details-of-the-install-script.md)). Its first lines are for the
person who reads it before running it, so it stays short.

- **One file for each release.** `scripts/install.sh` is the pattern, which does not work by itself: `scripts/release installer DIR` writes the version of
  `Cargo.toml` and the checksums of the four archives in DIR into it. So the script of a release installs that release, also when a newer one is out, and a
  checksum it does not know is an error, wherever the archive came from.
- **Where from.** From the release on GitHub, with `curl` or, without one, `wget`. A server that sends nothing is given up after a minute, with GNU `wget` after three tries of a minute. `QRUN_INSTALL_FROM` names another address, or a folder. To try the files of a
  run before anything is public: `gh run download ID --dir D`, put all files into one folder, and `QRUN_INSTALL_FROM=FOLDER sh FOLDER/install.sh`.
- **Where to.** `~/.local/bin`, or the folder in `QRUN_INSTALL_DIR`, a full path. A backquote, `$`, `"`, a backslash, a colon or a line break in the name is refused before anything is
  downloaded: a colon ends a folder in `PATH`, and `/etc/zprofile` of macOS runs a command in backquotes that is part of `PATH`. All happens in a temporary folder in there, and the last step is one `mv`, so
  there is always a whole `qrun`, and a daemon that runs keeps its file and its jobs. `cp` over it would break it on macOS
  ([upgrade](installing.md#upgrade)).
- **When it fails** it exits with 1, the last line is `qrun was not installed:` and the reason, and all is as before, with no file or folder left behind. It does so when it is
  stopped, on another system (for Windows it does not name `cargo install`, which fails there too) or processor, without a program for checksums, if the new `qrun` does not start, and if the `qrun` in the folder is a link or a folder. If only the
  shell is sent a signal, and not the download too, it stops when the download ends. A signal after the last step has begun is ignored: `qrun` is
  installed then, and it says so. SIGKILL can leave `.qrun-install.*` in the folder.
- **At the end** it prints the version and the path, and what to do next. If the command `qrun` is not the new one, that is the line for `PATH` and the files to put it
  into (and to make, because on a new Mac none is there), so that a new terminal, a login shell and the shell of an agent find it. It exits with 0 then. It writes into no such file itself.
  - zsh: `.zshenv`, which every zsh reads, and `.zprofile`, because in a login shell the system can change `PATH` after `.zshenv`: macOS puts `/usr/local/bin` and
    the folders of `/etc/paths.d` in front again, and Alpine sets it anew. Both are in the folder in `ZDOTDIR` if that is exported, because zsh looks there.
    But if `~/.zshenv` has the word `ZDOTDIR`, it is what sets it, and zsh reads that file first and only `.zprofile` in the other folder. A `ZDOTDIR` that is not exported
    cannot be seen by the installer.
  - bash: `.bashrc` for a terminal on Linux, which starts no login shell, and for a login shell the first that is there of `.bash_profile`, `.bash_login` and
    `.profile`. The stock `.bashrc` of Debian and Ubuntu stops before its end if there is no terminal, so it is not enough. `bash -c` reads neither and has the `PATH` of
    the program that started it. The same is said if `SHELL` is not set, as in many containers.
  - fish: `config.fish`. Any other shell: `.profile`, which only a login shell reads.

`tests/install.rs` shows all this with stand-ins for the binaries, and `scripts/release try-installer DIR` with the real ones.

## The published crate

`include` in `Cargo.toml` names what `cargo publish` uploads: the sources, `src/instructions.md`, `README.md` and `LICENSE`. cargo
adds `Cargo.toml` (rewritten, and as it was), `Cargo.lock` and `.cargo_vcs_info.json`, which holds the commit. Nothing else belongs in it, because a
published version can never be replaced or deleted. The tests stay out, so cargo warns that it ignores them.

A new file that the build reads and that is no `.rs` file has to be added to `include`, and to the list in the CI. If it is forgotten, only the build of
the package fails, not `cargo build` in the checkout. The list in the CI also has to be changed for a `.rs` file in a subfolder of `src/`, or with a
digit in its name. `cargo package --list` shows the files.

## Licences

A qrun binary holds the work of others: some 160 crates, the standard library of Rust and, on Linux, the C library musl.
Their licences ask for their texts to go along with it. Whoever hands out a binary makes the file with

```sh
scripts/licences TARGET > FILE
```

in the same checkout and with the same Rust toolchain as the build, and packs it next to the binary and `LICENSE`. It holds:

- the crates in the binary for that target, and, listed apart, the macros that wrote parts of its code. What only build scripts
  and tests use is left out;
- for each crate under the MPL-2.0 the address of its source;
- each text once: every file in a crate that is named like a licence or a notice, or is in a directory named so;
- the notices in all other files of a crate, such as "Copyright" at the top of a C file, each with the whole comment around it.
  Files that are not in the binary are searched too: a notice too many does no harm;
- the same for the standard library of Rust, from its source in the toolchain (component `rust-src`), and the page with
  licences that comes with the toolchain. For a musl target also the text of musl, and LLVM's libunwind, which Rust links in there.

It writes nothing to stdout and exits with 1:

- if a crate lacks the text of its licence. A file that only points to a licence does not count, and neither does a licence that the
  script does not know. A few crates come without their text. It is then in `scripts/licence-texts/`, taken from the repository of
  the crate, and the script names the versions it is for. With another version it fails until somebody has looked there again. It
  does the same for musl, whose version it reads from the toolchain;
- if a source file has a notice that nobody has looked at, for example in a new version of a crate. It prints each line with its file.
  Read the notice there. If it asks for no more than to be passed on, add the line to `scripts/licence-texts/looked-at.txt`; the script passes it on by
  itself. If it names another licence, that is a decision, as for a dependency. A new Rust can bring such a line too. That shows
  when the CI is started by hand or a release is made, not on a push ([CI](#ci)).

What it does not look at:

- directories `test`, `tests`, `benches` and `examples` at the top of a crate, changelogs, and `Cargo.toml`;
- code that was taken from elsewhere and only says so ("adapted from ..."), without words such as copyright, "(c)" with a year or a name,
  "licensed under", "License:", GPL or public domain (the list is in `scripts/licence-notices.awk`). "Licensed as above", which a README asks of
  contributions, does not count;
- in a file named like a licence, whether it says more than the licence that the crate names. The file is passed on whole. That of `procfs`
  also has the GNU Free Documentation License, for comments taken from manual pages, which are not in the binary;
- the source files of the crates that the standard library is built from (`library/vendor`). Rust's page has the licence files of each. They were
  read once, in Rust 1.99.1, and those in a binary of qrun had no notice that is not in the file anyway;
- the notices of the C library and the system libraries on macOS, which are not in the binary.

`deny.toml` lists the licences that a dependency may have
([decision](decisions/2026-12-26-licences-that-a-dependency-may-have.md)), and the CI fails with any other.

The script needs `jq` and `shasum`, and names the one that is missing.

## Known security holes

`cargo deny --locked check advisories` ([cargo-deny](https://github.com/EmbarkStudios/cargo-deny)) fails if the
[RustSec database](https://rustsec.org) has a notice about a crate in `Cargo.lock`. It runs before each release, and not on a push,
because a new notice would turn `main` red without a change here. The [release workflow](#the-release-workflow) starts with it; `gh workflow run ci.yml` runs it too. A notice that is accepted
stands in `deny.toml` with its reason.

## Dogfooding

The loop that builds qrun queues its heavy commands with `scripts/q run -g qrun-mac -- CMD`, and the test suite on Linux in the group `qrun-linux`
([dogfooding](decisions/2026-12-24-dogfood-the-queue.md), [the groups](decisions/2026-12-31-the-loop-has-queue-groups-of-its-own-and-lands-in-stacks.md)). `scripts/q` is a POSIX shell
script that picks the tool on every call. It takes only `run`, and it adds nothing to the
output and the exit code of the tool.

1. The qrun to use is `target/release/qrun` in the main checkout, whichever worktree the
   script is in, if `--version` exits 0 there. `QRUN_DOGFOOD=0` skips it. Otherwise it is
   the `qrun` on `PATH`.
2. That qrun runs directly: `QRUN run ARGS...`. With neither: one line on stderr, exit 125.

The built and the installed qrun use the same daemon, that of the machine's user, unless
`QRUN_HOME` is set ([where data lives](#where-data-lives)). So there is one daemon for all projects.
The two groups are the loop's own, each with a limit of 1: its suites take turns with each other, and can run beside a job that another project has in `heavy`. A
job is cancelled with the built `qrun cancel ID` and the id that `run` printed.

`tests/q.rs` runs the script with stand-ins for the built and the installed qrun in a
temporary repository.

## Constraints

- Output is small by design: every command prints as little as an agent needs.
- No colour unless stdout is a terminal and `NO_COLOR` is unset.
- One machine. No network, no remote queues.
