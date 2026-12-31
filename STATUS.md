# Status

The current state of the project. This is the one place to look to see where things
stand. The merger updates it with each merge. Counts are never copied elsewhere: other
files point here.

## Now

- **Current milestone**: 3. Released
- **Spec**: signed off 2026-12-24

## Waiting on you

This file keeps no list, so that it cannot go stale. Look in:

- `tickets/needs-input/`: questions only you can answer. Write your answer under
  `## Answer` in the ticket. The loop picks it up.
- `tickets/review/`, tickets with `owner: human`: merged work waiting for your review.
- `tickets/draft/`: ideas for work, waiting for you to promote them to `open/`.
- `docs/decisions/`, records with status `to review`: decisions agents made.

## What is built

<!-- One line per finished piece, grouped by milestone, newest milestone first. -->

### 3. Released

- "What stays the same" in docs/using.md says what scripts and agents can rely on in later versions, from 0.2.0 on.
- `SECURITY.md` says how to report a security hole in private.
- The steps of a release are written down (docs/releasing.md), and a workflow tries one as a newcomer does: it passed on clean machines with macOS and Linux.
- The docs for users and the block for agents say that what stands behind `&&` is not queued, that a job's environment, tokens included, is written to disk, and that a Linux desktop short of memory can end every job.
- Folders in the daemon's `jobs/` that no daemon made are left alone, and the installer's advice follows `ZDOTDIR`.
- Rare errors name their cause and cure, errors that send to `status` name `status --json`, and `--help` says what each argument is.
- On macOS a daemon that was started outside the login session ends soon after its last job, so that the next one starts inside and jobs get the keychain and dialogs; until then `run` and `submit` say so.
- Containers that share one `QRUN_HOME` share a queue only for the same folder, and their jobs no longer overlap after a cancel or a crash from another one.
- The README and docs/agents.md say of grok, unattended runs, the limits of a wait and sandboxes what the harnesses' own docs and sources say.
- The docs for users say what a stranger trips over: a command under `su -c` outlives a cancel, when output has colour, the umask and limits of a job, `time -l`, and the way back to an older version.
- A push to `main` ends the unfinished CI run of the push before it, and `scripts/ci` tells a run without a machine on GitHub from a failed check. Jobs that got no machine are started again by themselves.
- The note on a run attached to a running job says that it may miss edits since it began, and the docs say that a job reads its files as it runs, not when it is queued.
- A daemon stays in its own folder: after a move of the folder or a turned link it no longer writes into the queue that took its place.
- The README's comparison of two versions stops at a failure and prints a time for each run, and the docs for users say what `ran` cannot measure.
- A `run` or `wait` that gives up on the daemon says that its job may still run or have ended, and how to get its result.
- No script, test or function of the project unloads anything but a service of qrun, so an empty label can no longer end the login session.
- Every error of qrun ends with 125, also when the queue cannot be reached, so an exit 2 is always the job's own.
- On a full disk a finished job's result is still given, and qrun says what is wrong and where the output is.
- On macOS, a cancelled job whose processes keep starting one another is ended as a whole.
- On Linux a cancelled job is ended as a whole also where `/proc` hides other users' processes.
- A shared secret that is empty or cut short is replaced, and a command that finds it missing says how to end the daemon.
- qrun uses no `QRUN_HOME`, daemon folder or cache folder of another user, and only its own user can lock the lock file.
- On Linux the daemon starts in the user's systemd also from a system service or `sudo -u`, if the user lingers.
- On macOS the daemon keeps answering, and ends a job in time, while some program is slow to start.
- A line is printed when only a code for the terminal comes after its carriage return.
- `run` and `submit` refuse a script given on standard input (exit 125), where they reported ok for a script that never ran.
- Pruning old logs and results deletes only files that have a name qrun gives, so that other files in those folders stay.
- The installer's advice names every start file that makes `qrun` found in a new terminal, and it refuses a folder whose name goes wrong in `PATH`.
- Long worktree names in `status` are cut in the middle, and a leading date first, so that they stay apart.
- `status --watch` names a daemon that runs and cannot be reached, where it called the queue empty.
- `status` and the line of a saved result show control characters of a command or a path as spaces.
- Deleting the lock file while a command uses it no longer lets a second one in.
- The test for the memory of `qrun` measures `qrun` in a process of its own, also on a busy machine.
- A variable in front of the command can have a value with a space: `qrun run -- A='x y' CMD`.
- A folder for saved logs and results that qrun makes is closed to other users (mode 0700).
- Tests no longer fail when macOS takes long to scan a new program, a failed preparation says what it saw, and the docs say when macOS can hang up a job.
- After a stopped agent, the block for agents sends to `qrun status --json`, which always shows the ids of the jobs.
- No line that a command in another container can read names the daemon's process number; it names the file that holds it.
- The README is written for someone who has never seen the project, with the commands, the harnesses and the installation in `docs/using.md`, `docs/agents.md` and `docs/installing.md`.
- On Linux, a `run` or `wait` that goes on through an upgrade starts the daemon again from the new program when the daemon dies.
- `status` and `status --watch` show the project of each job in a column `PROJECT`, and `DIR` is the place in it.
- `scripts/install.sh` installs a released binary with one command, safely while the daemon runs; the release workflow writes it into the draft and tries it on the four systems.
- The block for agents says that a build outside the queue slows a benchmark, and that versions are compared in one job and in turns.
- On Linux, a user of a directory service keeps one queue also while the service is down, through the daemon that runs in the home folder of the user database.
- A workflow builds the four release binaries, runs a job with each and, on a tag `v*`, puts them into a draft release; it publishes nothing.
- A stopped `run` or `wait` that gets no time for its line still writes it if stderr takes it; two tests no longer fail on a busy machine.
- The block for agents says how an agent in Codex waits for a job in one turn, and names the harnesses of today.
- `status` marks a queued or running job whose `run` and `wait` calls were all stopped with `(nobody waits)`, and cuts a long directory at its start.
- The static Linux build finds the home folder of users from a directory service with `getent`, so such a user has one queue whatever `HOME` says.
- `qrun status --watch` shows a person the queue as a live table; it starts no daemon and does not count as a repeated check.
- A `run` or `wait` that is stopped says that its job goes on, and how to get its result or end it.
- The docs say that a container goes on after a cancel and how to end it, and when `timeout` does not end a `docker run`.
- The published crate holds only what the build needs and is version 0.2.0; the CI checks its files and its metadata. Publishing is for the human.
- `qrun instructions` prints the block for agents, the same text as in the README.
- The licence notices of the crates compiled into qrun can be written with `scripts/licences`, and a step on GitHub checks them.
- On Linux, a command gives up on a frozen daemon also when its connection queue is full.
- `log` says on stderr that a job is still running or queued, so that a copy that does not grow is not taken for a hung job.
- The docs say that jobs of different groups run at the same time, and what follows for jobs that must not disturb each other.
- The instructions for agents in the README are true in each harness they name, also in its sandbox, and say what to do when a wait is stopped.
- Under Gemini CLI, `run` and `wait` say every 4 minutes that they still wait, and a repeated `status` says not to poll.

### 2. Hardened

- A `wait` that is slow no longer starts one daemon after the other; three kinds of tests no longer depend on how fast the machine is.
- `docs/features/daemon.md` names a test for each statement or says why it has none, and the line about a daemon that cannot be reached advises `kill` only for a process known to be that daemon.
- When several jobs must be ended, one that cannot be or is late no longer takes the others' time; a late one is tried again in what is left.
- A command that begins with `-` or `+` is run as a command; the shell no longer reads it as its own options.
- On macOS, the rest of a finished job is ended also if a process of another user is among it, and jobs that end together share one time limit for that.
- On macOS, the next job of a group no longer starts while a process of the one before it is still ending and holds its port; two tests no longer fail now and then.
- A usage error is short, its repeated arguments cut to one line, and no longer advises a command that would queue the wrong job.
- `qrun submit` that is process 1 of a container and would take its daemon with it starts none and says to use `qrun run`; the line about a lost daemon says how to get past it.
- A job that is cancelled, or ended by a daemon that stops or after a crash, is ended from the outside in, so that on macOS it does not go on and the next job of the group does not start early.
- What a finished job leaves running in its process group is ended before the next job of the group starts; the README says how a job detaches something on purpose.
- Every statement in the docs of the commands names a test or says why it has none, and `tests/docs.rs` checks the names; on macOS `cancel` says `cancelled` also when the system ends the stopped job first.
- `cancel`, and a daemon that stops or finds jobs left after a crash, also end what a job started in a process group of its own, as `timeout` and cargo-nextest do.
- A command says that a job may have run when the queue stays unsavable and no daemon comes back, and attaches only to a job that is saved.
- `cancel` no longer says `cancelled`, or saves that result, for a queued job that started and ended just before its removal.
- On Linux, a command that finds the directory of a live daemon gone starts no second one: it names the process and exits 125.
- On Linux without a systemd user manager, a harness that stops one `run` or `wait` together with all its descendants no longer ends the daemon and every job with it.
- `run` and `submit` say `not queued` only of a job that has certainly not run and will not, also when the daemon refused to remove it or did not answer.
- `cancel` of a queued task has the queue saved first, and no longer prints `cancelled` when the daemon could not save that.
- On Linux, `qrun` starts no daemon where it is the one command of a sandbox that would kill it, a collected result can be read without a daemon, and the docs say what a logout does.
- The tests of `scripts/q` no longer fail now and then on Linux with "Text file busy".
- `last-id` keeps its number when it cannot be written, as on a full disk, and a job that could not be recorded says why.
- Each integration test has a `QRUN_HOME` of its own, so that two tests no longer share a daemon and a queue.
- A command no longer deletes or empties the log of a daemon that is alive, and a long wait for a daemon that does not answer adds little to it.
- A colour that a printed line had begun no longer stays on after an overwritten line whose lost part had codes.
- In a sandbox that keeps qrun from its socket or files, a command says so in one line, with the advice to run `qrun` outside it, instead of that the daemon does not run.
- A refusal says only what qrun knows and what can be done, a cut line leaves no colour on, NUL bytes of an emptied log are replaced by one line that says output was lost, and `wait` says when a task's queue file could not be read.
- One user has one queue: without `QRUN_HOME`, a command with another `HOME` no longer starts a second daemon.
- A queue file that cannot be read is kept, and qrun says what to do after a crash, with a command that also works in dash.
- A usage error exits 125, empty names and variables are not taken as names, `status` keeps each task on one line and `cancel` says when a job had already ended.
- `cancel` names the unfinished jobs that a cancelled job waited for, so that they do not go on without a word.
- A daemon that cannot save its queue no longer reports a passed job as killed, or a queued job as not queued.
- The docs say that a job on Linux that opens `/dev/stderr` or `/dev/stdout` empties its own log, and that `>&2` is safe; a test holds it.
- `run` and `submit` say how many jobs are ahead, what a job was attached to and which result nobody has read; the header no longer names the log.
- A test's command no longer waits for the children of other tests.
- The "do not poll" line of a repeated `status` says what is in the queue.
- The daemon and the test suite work on Linux, with and without a systemd user manager (CI on `main` passes on both).
- A job that never started is reported as that, not as a job that failed with exit 1.
- Two tests of the idle daemon no longer fail because of the machine's load.
- A daemon that has nothing to do ends itself, so that an upgraded qrun takes effect without a restart of the machine.
- The loop's heavy commands are queued in qrun alone: `scripts/q` no longer puts them inside agentq's queue.
- Every job has an empty input, so a job that reads it ends and no longer holds up its group.
- A workflow on GitHub runs the checks on macOS and on Linux with and without a systemd user manager, and checks the oldest supported Rust (it passes on `main`).
- The status of each decision record names the points a later record has changed.
- A job that calls `run` or `wait` for a group it holds is refused (exit 125) instead of waiting for itself for ever.
- A `run` or `wait` that would make jobs wait for each other's group for ever is refused (exit 125).
- A reader of the output that goes away no longer makes qrun panic; `run` and `wait` still exit with the job's code.
- The test that compares a job with a shell no longer fails when the test program has extra files open, as on GitHub's macOS machine.
- A finished job that nobody collected leaves the daemon, with its output and environment, after 7 days.
- `run` and `wait` print bounded output: at most 500 characters of a line and, without `--tail`, 25,000 for the whole; a log is read in pieces.
- A cut line shows its start and its end, and `run` and `wait` always print the result line.

### 1. Agreed behaviour

- The tool is renamed from agentq to qrun (crate, binary, messages, environment variables, directories); MIT `LICENSE` added.
- A bad config file (unreadable, `groups` not a table, or a syntax error) is reported as one `qrun:` line with a reason, exit 125; only a missing file is ignored.
- Proof that pueue's daemon can run inside our own binary: verdict go ([finding](docs/research/2026-12-24-built-in-daemon-proof.md)).
- qrun runs jobs through its own private pueue daemon (`qrun daemon`), started by itself on first use.
- qrun talks to its daemon through `pueue-lib`; the `pueue` program is no longer needed. Output is saved byte for byte, daemon errors are one line, and a frozen daemon no longer blocks a command for ever.
- The daemon is launched by launchd (macOS) or a systemd user unit (Linux), at normal priority and limits, not inside the starter's sandbox.
- A cancelled queued task is reported as cancelled, exit 130, to `run` and `wait`, instead of as a gone task.
- A `status` call that only repeats the last one is answered with one line.
- `wait` and `log` say which task a saved result belongs to; saved results have unique names that do not depend on the time zone.
- The daemon-stop test no longer fails now and then: it waits for the stopped daemon to end.
- The config file sets a group's limit on every command that queues a job.
- The loop queues its heavy commands through `scripts/q`, which uses the `qrun` built from `main` (dogfooding).
- Every task has a number of qrun's own that is never given to a second job.
- `submit` writes the "queued" note on stderr; tasks added with a `pueue` client can no longer share an id with a job of qrun.
- After a daemon crash (kill or panic), the next daemon ends the dead one's jobs before it starts any, so jobs do not overlap (macOS and Linux).
- `scripts/overlap-demo.sh` shows two jobs overlapping without qrun and not with it.

## Milestones

| Milestone | State | Review pack |
|---|---|---|
| 1. Agreed behaviour | signed off | [milestones/1-agreed-behaviour](milestones/1-agreed-behaviour/REPORT.md) |
| 2. Hardened | signed off | [milestones/2-hardened](milestones/2-hardened/REPORT.md) |
| 3. Released | ready for review; to publish it is the human's step | [milestones/3-released](milestones/3-released/REPORT.md) |
