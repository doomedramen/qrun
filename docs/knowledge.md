# Knowledge

Everything known about what qrun is. Items under "In scope" and "After the release" are chosen by the human. Under "Ideas",
one marked `PROPOSED:` waits for a yes or no, and one marked "Later" was put off by the human.

## In scope

### A terse job queue for agents, on top of pueue

One machine is shared by several AI coding agents. Heavy jobs must not overlap, and an
agent must not pay tokens for thousands of lines of output. qrun queues the job
through pueue and returns a small, fixed-shape report. (README, as built.)

### Become the standard for non-overlapping agent tasks

The human's goal (2026-12-24): qrun is what any AI agent reaches for to run a task
that must not overlap with another, such as a benchmark, whose results are wrong when
two run at once.

### What exists today (v0.2.0)

`run`, `submit`, `wait`, `status`, `log`, `cancel`, `instructions`, groups with limits, dedupe, saved
logs with 7-day pruning.

### Harden what exists

Chosen 2026-12-24. Edge cases fixed, a test for every command, and the behaviour the
docs describe confirmed. Comes first.

### Release it for other people

Chosen 2026-12-24. Packaging, install and docs so that someone else can use qrun.
Comes after hardening.

### macOS and Linux

Chosen 2026-12-24. Both are supported, so that Linux agents and cloud sandboxes are
covered. CI on both arrives in milestone 2; install on both in milestone 3.

### One-command install

Chosen 2026-12-24, for the release milestone. `cargo install --locked qrun` from crates.io,
plus prebuilt binaries (a Homebrew tap or an install script), so that an agent or a
person installs it in one step. It is an install script
([decision](decisions/2026-12-26-how-the-first-release-is-made.md)).

### Built-in daemon

Chosen 2026-12-24, for milestone 1. qrun carries pueue's daemon in its own binary and
starts it by itself, so that people install one thing and set up nothing, jobs are never
throttled, and a pueue they already use is left alone. It takes the place of "self-setup
of pueue", which was planned for the release milestone. Detail in
[daemon](features/daemon.md); reasons and costs in the
[decision](decisions/2026-12-24-built-in-daemon.md).

### Harness-neutral instructions

Chosen 2026-12-24, for the release milestone. The agent instructions are not tied to
Claude Code: a command, `qrun instructions`, prints the block for
`AGENTS.md` ([decision](decisions/2026-12-26-qrun-instructions-prints-the-block.md)), and the docs cover Claude Code, Codex,
Antigravity CLI, Gemini CLI, Grok Build (called Cursor until 2026-11-30) and others.

For Codex, which does not wake its agent, the block has the program that waits in one turn
([finding](research/2026-12-27-one-wait-in-one-turn.md), part 1).

The block also explains how to let qrun out of the sandbox of Claude Code, Codex, Antigravity CLI and Grok Build, and tells
agents to call `qrun run -C DIR -- CMD` as a plain command, because a `cd` or a redirection in the same
call keeps it in the sandbox. Chosen 2026-12-24
([decision](decisions/2026-12-24-review-pack-recommendations.md), 7;
[finding](research/2026-12-24-agent-sandboxes.md)).

### Notes that tell an agent what it needs to know

Chosen 2026-12-24, for milestone 2 ([decision](decisions/2026-12-24-review-pack-recommendations.md),
1, 2, 4, 5 and 6). Detail in [run](features/run.md) and [status](features/status.md).

- The "do not poll" line of `status` also says how many jobs run and wait.
- The note on attaching to a running job says how long it has been running, and that it may miss edits
  since it began. ([Finding](research/2026-12-24-one-id-two-jobs.md), part 4; the words are of 2026-12-30,
  [decision](decisions/2026-12-30-the-note-says-what-a-job-may-miss.md).)
- `run` and `submit` point to a finished result of the same command that nobody has read.
  ([Finding](research/2026-12-24-one-id-two-jobs.md), part 5.)
- The note at queueing says how many jobs are ahead.
  ([Finding](research/2026-12-24-use-it-as-an-agent.md), part 6.)
- The path of the log is printed once, in the result line.
  ([Finding](research/2026-12-24-use-it-as-an-agent.md), "What held".)

### What a finished job leaves running is ended with it

Chosen 2026-12-24, for milestone 2 ([decision](decisions/2026-12-24-review-pack-recommendations.md),
3). A server or watcher that a job left behind would disturb the next benchmark. A job that wants something
to outlive it has to detach it. Detail in [daemon](features/daemon.md), "What a job leaves running".
([Finding](research/2026-12-24-pueue-faults-that-reach-qrun.md), part 5.)

### A study: can the daemon refuse sandboxed callers?

Chosen 2026-12-24, for milestone 2, as a study only
([decision](decisions/2026-12-24-review-pack-recommendations.md), 8). A sandboxed agent that can reach
the daemon's socket can run commands outside its sandbox, and in Codex with network access on nobody has
to allow that. Studied: it can, which helps on macOS and hardly on Linux
([finding](research/2026-12-24-refusing-sandboxed-callers.md)). Decided 2026-12-31: qrun refuses none, and nothing is built
([decision](decisions/2026-12-31-sandboxed-callers-are-not-refused.md)).

### Two exceptions for Gemini CLI

Chosen 2026-12-24, for milestone 3 ([decision](decisions/2026-12-24-gemini-cli-exceptions.md)). Only where
`GEMINI_CLI=1` is set: `run` and `wait` print a short line every 4 minutes, because Gemini CLI cancels a
command that is silent for 5; and a repeated `status` gets the "do not poll" line although the output is a
terminal. Detail in [run](features/run.md) and [status](features/status.md).
([Finding](research/2026-12-24-waiting-in-each-harness.md), parts 3 and 4.)

### Tell an agent, or a person, what they cannot see

Chosen 2026-12-26, for milestone 3 ([decision](decisions/2026-12-26-answers-to-the-review-pack-of-milestone-2.md)).

- A `run` or `wait` that is stopped by TERM, INT or HUP prints one line on stderr and then ends by that signal as today:
  `qrun: stopped waiting; task 12 goes on: qrun wait 12 prints its result, qrun cancel 12 ends it`. An agent stopped its call,
  took the job for ended, and the job held its group for 33 minutes. The line reaches a person who presses Ctrl-C and, by its
  source, the agent in Gemini CLI. In Claude Code it lands in a file that the agent has no reason to open; there only the
  instructions help. ([Finding](research/2026-12-25-a-job-nobody-waits-for.md), "Option 2 in detail".)
- `log` of a job that has not ended says so in one line on stderr: `qrun: task 44 is still running; this is a copy of its output
  so far`, and for a queued one `qrun: task 45 is still queued`. The copy never grows, so an agent that looks at it twice takes
  the job for hung. ([Finding](research/2026-12-26-a-day-with-only-the-readme.md), part 5.)
- `status` shows the end of a long directory and not its start, because agents in worktrees differ in the last part, and marks
  a job whose wait was stopped. A job that was only submitted gets no mark, and the mark does not count as a change for the
  "do not poll" line. It is for a person, or a coordinator that has just stopped an agent and looks once; agents are not told to
  look. ([Finding](research/2026-12-25-a-job-nobody-waits-for.md), "Option 3 in detail";
  [seen again](research/2026-12-26-a-day-with-only-the-readme.md), part 6.)
- `status` names the project of each job, the folder of its git repository, beside the directory in it. One queue serves all projects
  of a machine, and the human could not tell which ones had jobs in it (2026-12-27).
- The instructions tell agents to put a time limit into a command that may hang: `qrun run -- timeout 600 CMD`, which ends with
  `failed (exit 124)`. A job that hangs holds its group until somebody cancels it, and the time limit of a harness ends only the
  `run`. qrun itself gets no time limit. ([Finding](research/2026-12-24-what-names-the-queue.md), part 4.)
- The instructions tell an agent that benchmarks to look at the CPU time beside the time on the clock (`/usr/bin/time -p CMD`), because a
  run that had to wait for a core shows there. The same loop took 0.9 to 1.9 s on the clock and 0.7 to 0.9 s of CPU.
  ([Measured](research/2026-12-25-telling-that-the-machine-was-busy.md); [what it does not show](research/2026-12-27-a-build-beside-the-benchmark.md), part 3.)
  What they say on builds and on comparing versions is the next item.

### Agents hear that their build disturbs others

Chosen 2026-12-27, for milestone 3 ([decision](decisions/2026-12-27-agents-hear-that-their-build-disturbs-others.md)). The instructions tell
every agent to compile outside the queue, but inside it if anyone on this machine benchmarks, and to compare versions in one job and in turns (A B A B).
The reason: another agent's build made a queued benchmark take 1.3 to 2.2 times as long, and that agent did not apply a line about benchmarks to
itself; and the same program became 1.5 times as fast within one job. Words only.
([Finding](research/2026-12-27-a-build-beside-the-benchmark.md), parts 1 and 2; [first inferred](research/2026-12-24-benchmark-isolation.md), part 2.)

### A live table for a person

Chosen 2026-12-26, for milestone 3 ([decision](decisions/2026-12-26-status-has-a-live-view-for-people.md)). `qrun status --watch` shows
the table of `status` and draws it again in place every second. For people only: agents wait. It is nothing more than the table. Detail in
[status](features/status.md), "Watching".

### Renamed to qrun

Chosen 2026-12-24, for milestone 1. The crate name `agentq` is taken on crates.io by
another project in the same niche, so the tool is renamed everywhere: crate, binary,
message prefix (`qrun:`), environment variables (`QRUN_*`), config and cache
directories (`~/.config/qrun`, `~/.cache/qrun`).

### MIT licence

Chosen 2026-12-24, for the public release.

### Dogfooding

Chosen 2026-12-24. The loop that builds qrun queues its own heavy commands through
the qrun built from `main` when that works, and through the globally installed tool
when it does not. Detail in the
[decision](decisions/2026-12-24-dogfood-the-queue.md).

### Move a waiting job to the front

Chosen 2026-12-29, for right after 0.2.0. `qrun bump ID` moves a queued job to the front of its group, for the case that a short urgent job
sits behind hours of other projects' jobs. It changes the order only: the running job is not touched, so jobs still do not
overlap. For people only: the block for agents does not name it, because agents that bump their own jobs would make the
order mean nothing. ([Ticket](../tickets/draft/2026-12-29-bump-a-waiting-job.md).)

### Pause the queue and let it go on

Chosen 2026-12-29, for right after 0.2.0. `qrun pause` lets the running jobs finish and starts no other until `qrun resume`, for the case
that a person needs a quiet machine for a while. Jobs can still be queued, and keep their order. It is for the whole queue, or with `-g` for one
group, and `--for 1h` ends it by itself, so that a forgotten pause does not hold everybody up. `status` and the commands that wait say that
the queue is paused. For people only, like `bump`: the block for agents does not name it.
([Ticket](../tickets/draft/2026-12-29-pause-and-resume-the-queue.md).)

### Refuse a job that is only `cd` or the like

Chosen 2026-12-31, for the next version ([decision](decisions/2026-12-31-a-job-that-is-only-cd-is-refused.md)). `qrun run -- cd web && ./bench.sh` queues only `cd web`; the shell
runs the benchmark outside the queue, and qrun has said `ok (exit 0)`. qrun will refuse a command that is only `cd`, `pushd`, `export`, `set`, `ulimit` or `umask` with its arguments, with exit 125 and a line that shows the
right form. That also stops the `&&`. `cargo build && ./bench` cannot be seen by qrun, so the docs warn in any case.
([Ticket](../tickets/open/2026-12-31-refuse-a-job-that-is-only-cd.md); [finding](research/2026-12-30-a-first-job-in-an-ordinary-project.md), part 1.)

## Out of scope

### Using a pueue the user has installed

qrun neither uses nor changes it. See the built-in daemon above.

## Features

- [run](features/run.md): queue, wait, print the tail, exit with the job's code.
- [submit and wait](features/submit-wait.md): the same in two steps, for long waits.
- [status](features/status.md): what is queued and running.
- [log](features/log.md): the full log of a task.
- [cancel](features/cancel.md): remove a queued task or kill a running one.
- [instructions](features/instructions.md): print the block that teaches agents to use qrun.
- [groups](features/groups.md): named queues with parallel limits.
- [daemon](features/daemon.md): the built-in daemon, started by itself.

## Functionality

### Dedupe

The same command, directory and group while queued or running attaches to the existing
task. Detail in [run](features/run.md).

### Queue wait and run time are reported apart

So that an agent does not read time in the queue as slowness of the job.

### Small output everywhere

Tail of N lines and of bounded size, one result line, one-line errors, no colour unless on a terminal.

### Agents poll instead of waiting (known problem)

The human, 2026-12-24: one of the biggest issues in real use was agents constantly
checking `qrun status` instead of waiting for the task to finish. Each check wakes
the agent and costs tokens, which is what qrun exists to avoid. The defences are the
wording of the instructions block in the README and the one-line answer below.

### A repeated status check gets one line

Chosen 2026-12-24, for milestone 1. A `status` call with nothing changed since the
last one prints a single "no change, do not poll" line. It works even on an agent
that ignores its instructions. Detail in [status](features/status.md).

### Queued jobs can get far less CPU on macOS (known problem)

Raised by the human, 2026-12-24. A daemon started with `brew services start pueue` is
throttled by macOS, and so is every job in it: 7 to 13 times less CPU than a shell
under load. The cause is how the daemon is launched, not pueue
([finding](research/2026-12-24-queued-job-priority.md)). The built-in
daemon is launched so that this cannot happen ([daemon](features/daemon.md)).

### Agent instructions in the README

A block for a project's `AGENTS.md`, teaching agents to use qrun: one wait
per task, no polling, compile outside the queue unless somebody benchmarks. `qrun instructions` prints it
([instructions](features/instructions.md)).

## After the release

Wanted by the human, but not as work of milestone 3.

### New features

Not wanted before hardening and release (2026-12-24). Those below are the first that are named.

### A result says when something else ran beside the job

Chosen 2026-12-26, for after the release ([decision](decisions/2026-12-26-answers-to-the-review-pack-of-milestone-2.md)).
One phrase in the result line, only when other programs used a core or more on average while the job ran:
`ran 4m05s, others used 9.1 of 10 cores`; the number also in the `.json`. If another job of qrun ran at the same time,
its id instead. The agent is told once, in the result it gets anyway, and decides itself whether to run again:
qrun would not refuse, wait for a quiet machine, or repeat. It covers builds outside the queue, which no benchmark tool
we looked at measures. The daemon can measure it with two readings per job; the method was tried on macOS from
outside the daemon, not on Linux. What it costs: about ten tokens in nearly every result on a busy machine, also for test
suites; and work that a job has done by a server, such as Docker, counts as "others".
([Finding](research/2026-12-25-telling-that-the-machine-was-busy.md);
[first one](research/2026-12-24-benchmark-isolation.md), part 4.)

### A low priority for long jobs

Chosen 2026-12-26, for after the release ([decision](decisions/2026-12-26-answers-to-the-review-pack-of-milestone-2.md)).
Agents of another project asked for it: a run of three hours sat in front of short tests of urgent work, and
their orchestrator used to move such a job back by hand with `pueue edit`. `run` and `submit` could take `--low`:
such a job starts only when no ordinary job waits. pueue's priorities do that, tried with a pueue client.
`status`, "N ahead" and dedupe would have to follow the new order, a low job may never get its turn, and
one that already runs is not interrupted. Until then a pueue client of the same version can still swap two queued
jobs, if it is given qrun's queue with `-c`; that is not supported.
([Finding](research/2026-12-24-what-names-the-queue.md), part 3.)

### A job can ask macOS for a permission in its own name

Chosen 2026-12-31, for after the release ([decision](decisions/2026-12-31-a-job-asks-macos-in-its-own-name-by-a-flag.md)). By a flag, so that a yes to screen recording holds for the job's own program and not for every
job. All other jobs stay as they are. ([Ticket](../tickets/open/2026-12-26-a-flag-for-the-jobs-own-permission.md); [finding](research/2026-12-26-permission-for-the-jobs-own-program.md).)

## Ideas

### PROPOSED: a Homebrew tap beside the install script

`brew install OWNER/tap/qrun` for people on a Mac who install everything that way, with `brew upgrade` for later versions. It needs a second
repository, `homebrew-tap`, made by the human, and at each release either a change there by hand or a token that can write to it. Not needed for
milestone 3 ([decision](decisions/2026-12-26-how-the-first-release-is-made.md), 2).
([Finding](research/2026-12-24-release-path.md), part 5.)

### PROPOSED: lock each published release on GitHub

A setting of the repository, "immutable releases", that only the human can turn on. The files and the tag of a published release can then not be changed any more, by an
intruder either, and GitHub signs a record of them that anyone can check with `gh release verify`. It fits the draft that is planned, and needs nothing in the workflow. The price: a
release with a fault cannot be mended, and its tag never used again, only followed by a new number, which is the plan anyway. It has to be on before a release is published to count for it.
([Finding](research/2026-12-27-a-strangers-first-install.md), part 4.)

### PROPOSED: a daemon says which older commands it can serve

Of use only if it is in 0.2.0, the first release. A command of 0.2.0 refuses each daemon whose pueue library has another version number, exit 125, and no later release can change that. pueue raises the
number with every release, although the messages have stayed the same since 4.0.0. A daemon could write the numbers it can serve into a file beside its socket, and a command that does not know the
greeting would look there for its own. Later versions could then decide what 0.2.0 may do. It helps a `run` or `wait` that goes on through an upgrade and loses its daemon, and a
machine with two installations of different age. Without it both are safe, but get exit 125 until the newer daemon has ended. The price: one more file that every later version has to keep, and a wrong
number in it would let an old command misread a new daemon. Not tried. ([Finding](research/2026-12-27-what-0-2-0-fixes-for-good.md), part 3.)

### PROPOSED: a `run` in the group that its own job holds just runs the command

`qrun run -- make test` fails today if the target `test` calls `qrun run` itself, so a project cannot put qrun into its own `Makefile` and
stay safe for agents that queue `make test`. qrun refuses the inner call and says to run the command without qrun. It could do that itself, as xq, incoda,
busybee and lockout do. Only for the group of the job itself; every other refusal stays. The price: two such calls side by side in one job
(`make -j2`) would overlap inside its place. Today both are refused.
([Finding](research/2026-12-26-other-queues-for-agents.md), part 5.)

### PROPOSED: a recipe for a hook that sends an agent to the queue

Agents run a heavy command directly although the instructions say otherwise. Claude Code and Codex can run a hook before a shell command that
refuses it with a reason: `queue this: qrun run -- cargo bench ...`. A project lists its heavy commands there. No change to qrun, only a few lines in the README;
they cost an agent nothing until it makes the mistake. Not tried in a harness.
([Finding](research/2026-12-26-other-queues-for-agents.md), part 4.)

By their docs, Antigravity, Copilot CLI, Grok Build, Kiro, Devin CLI, Droid and Goose can do the same. A script tried by hand also refused `cargo test --no-run` and a commit message with
`cargo test` in it, so the recipe has to be written with care. ([Finding](research/2026-12-29-harnesses-that-kill-a-wait.md), part 5.)

### PROPOSED: a hook that gives every session the block, in place of a copy in `AGENTS.md`

Claude Code and Codex add what a `SessionStart` hook prints to what the agent sees. With `qrun instructions` as that hook, in the user's own settings, every project has the block at
once, always in the text of the installed version, and no file of a project is changed. No change to qrun: some lines in `docs/agents.md`. The price: it is per person, so a team still needs
`AGENTS.md`; Codex asks its user to trust the hook; subagents of Claude Code do not get the text. To be tried in both before it is written down.
([Finding](research/2026-12-29-harnesses-that-kill-a-wait.md), part 4.)

### PROPOSED: one plugin that brings the block to five harnesses

Agent Plugins 1.1 (December 2026) lets one package with a hook work in Codex, GitHub Copilot, Antigravity, Grok Build and Kiro. The hook has to answer in JSON, so `qrun instructions` would need a way
to print the block in that form. The price: a new option, a package to keep and to publish, and a format that is two weeks old. Better after the release, and after the hook above has shown
that it helps. ([Finding](research/2026-12-29-harnesses-that-kill-a-wait.md), part 4.)

### PROPOSED: under Codex, `submit` prints the call that waits in one turn

Codex hands a waiting command back to its agent after 30 seconds, and tells most of its models not to wait longer than 60. A wait of hours in one turn is possible, but only with a call that no agent
finds by itself. Codex sets `CODEX_CI=1` for every command, so `submit` could print that call there, with the ID filled in, and `wait` could be left as it is. It comes at the moment it is needed, also to an
agent that has forgotten the block. The price: a second special case for one harness, after Gemini CLI, about 60 tokens for each `submit` there, and a text that is wrong when Codex changes its tools. Not
tried in Codex. ([Finding](research/2026-12-27-one-wait-in-one-turn.md), parts 1 and 2.)

### PROPOSED: one line in `AGENTS.md` in place of the block

The block is read in every session, also where nothing heavy is run, and is out of date after an upgrade until it is pasted again. The README could offer one
line beside it: *before you run a test suite, a benchmark or anything else heavy, run `qrun instructions` and follow it*. Two other tools do so. The price: an
agent that skips the call knows nothing. Which works better was not measured. It needs only `qrun instructions`, which exists.
([Finding](research/2026-12-26-other-queues-for-agents.md), part 6.)

### PROPOSED: `cancel` says when a container may go on

`qrun cancel` ends Docker's client, not the container, which then works beside the next job. `cancel` lists the processes of the job before it ends them, so it could
see one called `docker` or `podman` and add one line: `qrun: the job used docker: its container may still run (docker ps)`. It costs nothing in all other cases,
and reaches the agent at the moment it matters. The price: a list of names in the code, and a line that is sometimes wrong, as after a `docker ps`. Not tried.
([Finding](research/2026-12-27-where-two-jobs-still-overlap.md), part 1.)

### PROPOSED: the result line says that the job had begun before the call

An agent that edits its code and runs the same command again while the old job runs gets the old job's result. The note that says so is the first line, on stderr. With `2>&1 | tail -3` it is gone,
and the report looks like that of a new job. For a `run` that was attached to a running job the result line could say it again: `ok (exit 0), began 3m05s before this call, waited ...`.
About 8 tokens, only in that case. The price: the line that agents and scripts read gets one more form, so it is better decided before the release than after. It does not help `submit` with a later `wait ID`, which
does not know who asked. Not tried. ([Finding](research/2026-12-30-a-shared-job-and-later-edits.md), part 3.)

### A scheduler of our own in place of pueue

The human, 2026-12-24: needed if the CPU priority problem could not be got around. It
can, so this stays an idea. Two things would open it again: pueue being abandoned (its
author is looking for a maintainer), or a need that a thin layer cannot meet.

### Other answers to polling (not chosen 2026-12-24)

Offered with the repeat-check line and not picked: the queued notes of `submit` and
`run` telling the agent to start one wait and stop; `status --wait`, which blocks
until the queue changes; removing `status` from the agent instructions block. Not
rejected; not to be built unless the human moves them to "In scope".

### Later: keep the computer awake while a job runs

Put off by the human, 2026-12-26 ([decision](decisions/2026-12-26-answers-to-the-review-pack-of-milestone-2.md)),
because it would also hold a laptop on battery awake.
qrun does nothing against idle sleep, and an agent that stops and waits may no longer prevent it either.
The daemon could do so while a job runs, as `caffeinate -i` and `systemd-inhibit` do. Not tried.
([Finding](research/2026-12-24-benchmark-isolation.md), part 3.)

### Later: a result that could not be printed counts as unread

Put off by the human, 2026-12-26 ([decision](decisions/2026-12-26-answers-to-the-review-pack-of-milestone-2.md)),
because it does not help where the output goes to a file, as in the background commands of Claude Code.
When a harness dies and its `run` lives on, `run` collects the result and prints it to nobody. The same command
again then runs a second time, without the line that names the finished task. `run` could mark the saved result as
unread when its pipe was closed before the first byte. Not tried.
([Finding](research/2026-12-25-when-a-harness-stops-a-wait.md), part 6.)

## Rejected

### Keeping the name agentq (2026-12-24)

Publishing as `agentq-cli` with a binary called `agentq`, or skipping crates.io to
keep the name: both turned down in favour of a rename, because the crate `agentq`
already exists in the same niche.

### Supporting an installed pueue, 4.0.0 and newer (2026-12-24)

Chosen and replaced on the same day: with the daemon built in there is no outside pueue
whose version could be wrong.

### Asking people to run a different pueue service (2026-12-24)

A shipped LaunchAgent with README steps and a warning. Turned down because other people
should not have to set up anything.

### A group that runs alone (2026-12-26)

A group marked exclusive would run a job only while no other group does, as Bazel's `exclusive` tag does for
tests. Turned down ([decision](decisions/2026-12-26-answers-to-the-review-pack-of-milestone-2.md)): putting
everything heavy into one group does the same today, and a rule of our own on top of pueue's limits goes against "stay a thin
layer". ([Finding](research/2026-12-24-benchmark-isolation.md), part 1.)

### Refuse a job's own group only when it would really wait for ever (2026-12-26)

A `run` inside a job is refused in the group of every unfinished job that it was queued from, also where
that job waits for nobody, or a place in the group is free. The check for jobs that wait for each other could
tell these cases. Turned down ([decision](decisions/2026-12-26-answers-to-the-review-pack-of-milestone-2.md)):
the simple rule is safe, and it has to stay anyway for jobs that go through another `QRUN_HOME` or an older qrun, which that
check does not see. ([Finding](research/2026-12-24-jobs-that-call-qrun.md), part 3.)

### A `run` inside a job prints all of its output (2026-12-26)

Its output goes to the log of the outer job, not to an agent, so it could be printed there in full. Turned down
([decision](decisions/2026-12-26-answers-to-the-review-pack-of-milestone-2.md)): the output would be saved
twice. ([Finding](research/2026-12-24-jobs-that-call-qrun.md), part 4.)

### Signing the release binaries with a Developer ID, for now (2026-12-26)

macOS ties a permission, such as reading in Documents, to the signature. The present one changes with every
build, so the user is probably asked again after each upgrade. A Developer ID signature stays the same. Turned down for now
([decision](decisions/2026-12-26-answers-to-the-review-pack-of-milestone-2.md)): it needs a paid Apple
developer account. It would not help who builds qrun with cargo either. Not tried.
([Finding](research/2026-12-24-macos-protected-folders.md).)

### A name in the config file that qrun does not know is an error (2026-12-26)

`[group]` in place of `[groups]` is ignored without a word, and the group runs with limit 1: safe, but not what was
asked for. Turned down ([decision](decisions/2026-12-26-answers-to-the-review-pack-of-milestone-2.md)): an older
qrun would refuse a file written for a newer one. ([Finding](research/2026-12-26-a-day-with-only-the-readme.md), part 7.)

### End a job some time after its wait was stopped (2026-12-26)

It would free the group by itself. Turned down
([decision](decisions/2026-12-26-answers-to-the-review-pack-of-milestone-2.md)): a time limit of a harness
looks the same to qrun as an agent that gave up, so it would kill long jobs that somebody still wants, against "no lost job" and
the promise in [run](features/run.md). A `timeout` that the caller puts into the command does it without a guess.
([Finding](research/2026-12-25-a-job-nobody-waits-for.md), "Why not end the job".)

### Start a waiting job at once, beside what runs (2026-12-29)

A `detach` that runs a job now, whatever its place in the queue. Turned down by the human: it makes the overlap that qrun is there to
prevent, and the job beside it, perhaps a benchmark, gets a wrong result with nothing that says why. A job that can run
beside the others belongs in a group of its own (`-g`). The name would also mislead: elsewhere "detach" means to go on in the background.
