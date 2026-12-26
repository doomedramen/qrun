# Knowledge

Everything known about what qrun is. Items under "In scope" are chosen by the human;
proposals sit under "Ideas" marked `PROPOSED:` until chosen.

## In scope

### A terse job queue for agents, on top of pueue

One machine is shared by several AI coding agents. Heavy jobs must not overlap, and an
agent must not pay tokens for thousands of lines of output. qrun queues the job
through pueue and returns a small, fixed-shape report. (README, as built.)

### Become the standard for non-overlapping agent tasks

The human's goal (2026-12-24): qrun is what any AI agent reaches for to run a task
that must not overlap with another, such as a benchmark, whose results are wrong when
two run at once.

### What exists today (v0.1.0)

`run`, `submit`, `wait`, `status`, `log`, `cancel`, groups with limits, dedupe, saved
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

Chosen 2026-12-24, for the release milestone. `cargo install qrun` from crates.io,
plus prebuilt binaries (a Homebrew tap or an install script), so that an agent or a
person installs it in one step.

### Built-in daemon

Chosen 2026-12-24, for milestone 1. qrun carries pueue's daemon in its own binary and
starts it by itself, so that people install one thing and set up nothing, jobs are never
throttled, and a pueue they already use is left alone. It takes the place of "self-setup
of pueue", which was planned for the release milestone. Detail in
[daemon](features/daemon.md); reasons and costs in the
[decision](decisions/2026-12-24-built-in-daemon.md).

### Harness-neutral instructions

Chosen 2026-12-24, for the release milestone. The agent instructions are not tied to
Claude Code: a command (for example `qrun instructions`) prints the block for
`AGENTS.md`, and the docs cover Claude Code, Codex, Cursor and others.

The block also explains how to let qrun out of the sandbox of Claude Code, Codex and Cursor, and tells
agents to call `qrun run -C DIR -- CMD` as a plain command, because a `cd` or a redirection in the same
call keeps it in the sandbox. Chosen 2026-12-24
([decision](decisions/2026-12-24-review-pack-recommendations.md), 7;
[finding](research/2026-12-24-agent-sandboxes.md)).

### Notes that tell an agent what it needs to know

Chosen 2026-12-24, for milestone 2 ([decision](decisions/2026-12-24-review-pack-recommendations.md),
1, 2, 4, 5 and 6). Detail in [run](features/run.md) and [status](features/status.md).

- The "do not poll" line of `status` also says how many jobs run and wait.
- The note on attaching to a running job says how long it has been running, and that it does not see
  later changes. ([Finding](research/2026-12-24-one-id-two-jobs.md), part 4.)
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
([finding](research/2026-12-24-refusing-sandboxed-callers.md)). The human decides on the result before
anything is built.

### Two exceptions for Gemini CLI

Chosen 2026-12-24, for milestone 3 ([decision](decisions/2026-12-24-gemini-cli-exceptions.md)). Only where
`GEMINI_CLI=1` is set: `run` and `wait` print a short line every 4 minutes, because Gemini CLI cancels a
command that is silent for 5; and a repeated `status` gets the "do not poll" line although the output is a
terminal. Detail in [run](features/run.md) and [status](features/status.md).
([Finding](research/2026-12-24-waiting-in-each-harness.md), parts 3 and 4.)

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

## Out of scope

### Using a pueue the user has installed

qrun neither uses nor changes it. See the built-in daemon above.

## Features

- [run](features/run.md): queue, wait, print the tail, exit with the job's code.
- [submit and wait](features/submit-wait.md): the same in two steps, for long waits.
- [status](features/status.md): what is queued and running.
- [log](features/log.md): the full log of a task.
- [cancel](features/cancel.md): remove a queued task or kill a running one.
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

A block to paste into a project's `AGENTS.md`, teaching agents to use qrun: one wait
per task, no polling, compile outside the queue.

## Ideas

### A scheduler of our own in place of pueue

The human, 2026-12-24: needed if the CPU priority problem could not be got around. It
can, so this stays an idea. Two things would open it again: pueue being abandoned (its
author is looking for a maintainer), or a need that a thin layer cannot meet.

### Other answers to polling (not chosen 2026-12-24)

Offered with the repeat-check line and not picked: the queued notes of `submit` and
`run` telling the agent to start one wait and stop; `status --wait`, which blocks
until the queue changes; removing `status` from the agent instructions block. Not
rejected; not to be built unless the human moves them to "In scope".

### PROPOSED: advice for benchmarks in the instructions

Three lines for agents: where benchmark results matter, queue builds too, in the same group, because a build
outside the queue disturbs a benchmark; compare two versions in one job, not in two; and look at the CPU time
beside the time on the clock (`/usr/bin/time -p CMD`), because a run that had to wait for a core shows there: the
same loop took 0.9 to 1.9 s on the clock and 0.7 to 0.9 s of CPU. It narrows the
present advice to compile outside the queue. Costs words only.
([Finding](research/2026-12-24-benchmark-isolation.md), part 2;
[measured](research/2026-12-25-telling-that-the-machine-was-busy.md).)

### PROPOSED: keep the computer awake while a job runs

qrun does nothing against idle sleep, and an agent that stops and waits may no longer prevent it either.
The daemon could do so while a job runs, as `caffeinate -i` and `systemd-inhibit` do. It would
then also hold a laptop on battery awake. Not tried.
([Finding](research/2026-12-24-benchmark-isolation.md), part 3.)

### PROPOSED: say when something else ran beside a job

One phrase in the result line, only when other programs used a core or more on average while the job ran:
`ran 4m05s, others used 9.1 of 10 cores`; the number also in the `.json`. If another job of qrun ran at the same time,
its id instead. The agent is told once, in the result it gets anyway, and decides itself whether to run again:
qrun would not refuse, wait for a quiet machine, or repeat. It covers builds outside the queue, which no benchmark tool
we looked at measures. The daemon can measure it with two readings per job; the method was tried on macOS from
outside the daemon, not on Linux. Against it: about ten tokens in nearly every result on a busy machine, also for test
suites; work that a job has done by a server, such as Docker, counts as "others". A smaller yes: only in the `.json`,
which no agent sees unless it looks.
([Finding](research/2026-12-25-telling-that-the-machine-was-busy.md);
[first one](research/2026-12-24-benchmark-isolation.md), part 4.)

### PROPOSED: a group that runs alone

A group marked exclusive runs a job only while no other group does, as Bazel's `exclusive` tag does for
tests. Today the same is reached by putting everything heavy into one group. It needs a rule of our own on
top of pueue's limits, so it goes against "stay a thin layer".
([Finding](research/2026-12-24-benchmark-isolation.md), part 1.)

### PROPOSED: refuse a job's own group only when it would really wait for ever

A `run` inside a job is refused in the group of every unfinished job that it was queued from, also where
that job waits for nobody, or a place in the group is free. The check for jobs that wait for each other can
tell these cases, and would let them wait as usual. The present rule has to stay for jobs that go through
another `QRUN_HOME` or an older qrun, which that check does not see.
([Finding](research/2026-12-24-jobs-that-call-qrun.md), part 3.)

### PROPOSED: a `run` inside a job prints all of the output

Its output goes to the log of the outer job, not to an agent. Printed in full there, the outer header would
count all lines and its "full log" would be full; what the agent sees stays bounded by the outer `run`. The
output is then saved twice. Not tried. ([Finding](research/2026-12-24-jobs-that-call-qrun.md), part 4.)

### PROPOSED: a low priority for long jobs

Agents of another project asked for it: a run of three hours sat in front of short tests of urgent work, and
their orchestrator used to move such a job back by hand with `pueue edit`. `run` and `submit` could take `--low`:
such a job starts only when no ordinary job waits. pueue's priorities do that, tried with a pueue client.
`status`, "N ahead" and dedupe would have to follow the new order, a low job may never get its turn, and
one that already runs is not interrupted. Until then a pueue client of the same version can still swap two queued
jobs, if it is given qrun's queue with `-c`; that is not supported.
([Finding](research/2026-12-24-what-names-the-queue.md), part 3.)

### PROPOSED: tell agents to put a time limit into a command that may hang

A job that hangs holds its group until somebody cancels it, and the time limit of a harness ends only the
`run`. One line in the instructions: `qrun run -- timeout 600 CMD`, which ends with `failed (exit 124)`. A time
limit in qrun itself would be a feature; pueue's author declined one for this reason. Costs words only.
Whether every supported macOS has `timeout` was not checked. It must be the whole command: below a shell, what it
started outlives a `cancel` ([finding](research/2026-12-24-cancelled-job-goes-on.md)).
([Finding](research/2026-12-24-what-names-the-queue.md), part 4.)

### PROPOSED: sign the release binaries with a Developer ID

macOS ties a permission, such as reading in Documents, to the signature. The present one changes with every
build, so the user is probably asked again after each upgrade. A Developer ID signature stays the same. It
needs a paid Apple developer account, and does not help who builds qrun with cargo. Not tried.
([Finding](research/2026-12-24-macos-protected-folders.md).)

### PROPOSED: a result that could not be printed counts as unread

When a harness dies and its `run` lives on, `run` collects the result and prints it to nobody. The same command
again then runs a second time, without the line that names the finished task. `run` could mark the saved result as
unread when its pipe was closed before the first byte. It would not help where the output goes to a file, as in the
background commands of Claude Code. Not tried.
([Finding](research/2026-12-25-when-a-harness-stops-a-wait.md), part 6.)

### PROPOSED: a `run` or `wait` that is stopped says that its job goes on

An agent stopped its call, took the job for ended, and the job held its group for 33 minutes. On TERM, INT and HUP
`run` and `wait` would print one line on stderr and then end by that signal as today:
`qrun: stopped waiting; task 12 goes on: qrun wait 12 prints its result, qrun cancel 12 ends it`. It costs nothing
until a stop and can lose no work. It reaches a person who presses Ctrl-C and, by its source, the agent in Gemini
CLI. In Claude Code it lands in a file that the agent has no reason to open; there only the instructions help, and that
sentence is in the ticket `2026-12-24-instructions-true-in-each-harness.md`. Recommended, as the smallest change to the
program. Tried with a script, not built. ([Finding](research/2026-12-25-a-job-nobody-waits-for.md).)

### PROPOSED: `status` marks a job whose wait was stopped, and shows the end of its directory

For a person, or a coordinator that has just stopped an agent and looks once: which job was left, and whose is it? A
job that was only submitted gets no mark, and the mark does not count as a change for the "do not poll" line. The
directory would be cut at its start, not at its end: agents in worktrees differ in the last part, which the table
leaves out today. Agents are not told to look. Recommended after the one above; the second half can be had alone.
([Finding](research/2026-12-25-a-job-nobody-waits-for.md), "Option 3 in detail". Seen again on 2026-12-26: the same
command from two worktrees gave two lines that differ in the id only,
[finding](research/2026-12-26-a-day-with-only-the-readme.md), part 6.)

### PROPOSED: `log` says when it gives a copy of an unfinished job's output

`qrun log ID` of a running job prints the path of a copy that never grows, so an agent that looks at it twice takes the job
for hung. One line on stderr, as for a saved result: `qrun: task 44 is still running; this is a copy of its output so far`,
and for a queued one `qrun: task 45 is still queued`, where `log --print` prints nothing today. It costs about 20 tokens, only
where somebody looks. That the README says it is in a ticket already. Recommended.
([Finding](research/2026-12-26-a-day-with-only-the-readme.md), part 5.)

### PROPOSED: a name in the config file that qrun does not know is an error

`[group]` in place of `[groups]` is ignored without a word, and the group runs with limit 1: safe, but not what was
asked for. Against it: an older qrun would refuse a file written for a newer one.
([Finding](research/2026-12-26-a-day-with-only-the-readme.md), part 7.)

### PROPOSED, advised against: end a job some time after its wait was stopped

It is the only one of these that frees the group by itself. But a time limit of a harness looks the same to qrun as an
agent that gave up, so it would kill long jobs that somebody still wants, against "no lost job" and the promise in
[run](features/run.md). A `timeout` that the caller puts into the command does it without a guess (see "tell agents to put
a time limit" above). ([Finding](research/2026-12-25-a-job-nobody-waits-for.md), "Why not end the job".)

### New features

Not wanted before hardening and release (2026-12-24). None named yet.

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
