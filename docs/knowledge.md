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

Tail of N lines, one result line, one-line errors, no colour unless on a terminal.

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

### Instructions that fit a sandboxed agent

PROPOSED: the instructions block (and the planned `qrun instructions` command) says how to
let qrun out of the sandbox of Claude Code, Codex and Cursor. It also tells agents to call
`qrun run -C DIR -- CMD` as a plain command, because a `cd` or a redirection in the same
call keeps it in the sandbox. ([Finding](research/2026-12-24-agent-sandboxes.md).)

### The daemon refuses sandboxed callers

PROPOSED: a sandboxed agent that can reach the daemon's socket can run commands outside its
sandbox, and in Codex with network access on nobody has to allow that. The daemon could
refuse a caller that is itself in a sandbox, unless the config allows it. Whether this can
be built on pueue's daemon was not studied.
([Finding](research/2026-12-24-agent-sandboxes.md).)

### A job is over when its last process is

PROPOSED: today a job is over when its first process ends. A server or watcher that it
left behind runs on beside the next job, and disturbs a benchmark. Two ways to change that:
end what is left of the job, as `cancel` does, or let the next job wait for it, as `flock`
and `nq` do. The first is recommended: with the second, one forgotten server stops the
queue. Its price is that a job can no longer start something on purpose that outlives it,
unless that leaves the job's process group.
([Finding](research/2026-12-24-pueue-faults-that-reach-qrun.md), part 5.)

### Dedupe that does not hand out an outdated result

PROPOSED: today the same command, directory and group is enough to attach to a running job.
An agent that fixes its code and starts the tests again gets the result of the code before
the fix, and one that sets another environment variable gets the result for the old value.
Three ways to change that, the first recommended:

- Say in the "attached" note how long the job has been running, and that it does not see later
  changes. Cheap, but the agent has to act on it.
- Attach only to a job that is still queued, since that one has not read the files yet. Then
  the same request from two agents can run twice, and a `run` that a harness killed can no
  longer be picked up by the same command while its job runs.
- Compare the environment too. Agents' environments probably differ in things that do not
  matter, such as a session id, and then dedupe would hardly ever apply.

([Finding](research/2026-12-24-one-id-two-jobs.md), part 4.)

### Point to a result that nobody has read

PROPOSED: when a harness kills `run` and the job ends after that, its result stays unread,
`status` does not show it, and the same command runs the whole job again. `run` could add one
line in that case: `qrun: task 12, the same command, finished 2m ago; qrun wait 12 prints its
result`. ([Finding](research/2026-12-24-one-id-two-jobs.md), part 5.)

### Say how long the queue is when a job is queued

PROPOSED: the note of `run` and `submit` says what is ahead: `qrun: queued task 5 in group
heavy, 3 ahead`. An agent has to choose between `run` and `submit` by how long the wait will be,
and today it can learn that only from a `status` call.
([Finding](research/2026-12-24-use-it-as-an-agent.md), part 6.)

### Print the path of the log once

PROPOSED: when output is cut, the path is in the header and again in the result line. The
header could say only `qrun: last 60 of 4210 lines`.
([Finding](research/2026-12-24-use-it-as-an-agent.md), "What held".)

### A sign of life while waiting

PROPOSED: Gemini CLI cancels a command that prints nothing for 5 minutes, and `run` and `wait` are silent
until the job ends. They could print one short line on stderr every 4 minutes, such as
`qrun: task 12 still queued, 2 ahead`. The recommended form prints it only where `GEMINI_CLI=1` is set, so
that no other agent pays for it. The job itself survives the cancel either way.
([Finding](research/2026-12-24-waiting-in-each-harness.md), part 3.)

### The "do not poll" line for an agent at a terminal

PROPOSED: Gemini CLI runs commands in a pseudo-terminal, so a repeated `status` there always prints the
table: the one line is only for output that is not a terminal. `status` could treat a terminal as an
agent's where `GEMINI_CLI=1` is set, and leave out colour there. It changes a rule the human chose, "a
person at a terminal always gets the table", only for a shell that Gemini CLI started.
([Finding](research/2026-12-24-waiting-in-each-harness.md), part 4.)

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
