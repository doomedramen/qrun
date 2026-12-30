# Research

What the loop spends its research turns on, and what it has found. About one turn in
`research_every` (see `.loop/config.toml`) is a research turn. The human owns the
agenda on this page and may change it at any time; the loop follows whatever it says
on its next research turn.

## Tracks

Standing lines of research. A research turn takes the track that was run longest ago,
so every track gets its share. Add, change or remove tracks freely. Each track says:

- **Kind**: `outside` (study other projects and references) or `inside` (study this
  project as it is now).
- **Look at**: what to study. Name things: which projects, which part of this one.
- **Looking for**: what a useful finding would be.
- **Last run**: the date of its last research turn. The researcher keeps this current.

### Job queues

- **Kind**: outside
- **Look at**: pueue itself (changelog, open issues, since qrun depends on it),
  task-spooler, nq, GNU parallel's `sem`, `flock`.
- **Looking for**: edge cases they hit, features their users ask for, how they report
  results, and anything in a new pueue release that qrun must follow.
- **Last run**: 2026-12-29

### Agent harness conventions

- **Kind**: outside
- **Look at**: how Claude Code, Codex, Cursor and other agent harnesses handle long
  commands, timeouts, background jobs and `AGENTS.md`.
- **Looking for**: what qrun's output and its instructions block must do to suit
  each harness.
- **Last run**: 2026-12-29

### CLI release practice

- **Kind**: outside
- **Look at**: how small Rust CLIs (ripgrep, hyperfine, just) do CI, cross-platform
  binaries, Homebrew and install scripts.
- **Looking for**: the simplest sound release path for qrun.
- **Last run**: 2026-12-29

### Benchmark isolation

- **Kind**: outside
- **Look at**: how benchmarking tools (hyperfine, criterion) and CI systems keep runs
  from disturbing each other: CPU pinning, load checks, warm-up.
- **Looking for**: what else, beyond not overlapping, makes a queued benchmark's
  result trustworthy. Findings are ideas for the human, not scope.
- **Last run**: 2026-12-30

### Use it as an agent

- **Kind**: inside
- **Look at**: every command, run with real jobs the way an agent would. Count the
  output.
- **Looking for**: anything wrong, confusing, or wordier than it needs to be.
- **Last run**: 2026-12-30

### Races and identity

- **Kind**: inside
- **Look at**: two qrun processes at once, pueue reusing ids, cancel during wait, a
  killed `run`.
- **Looking for**: any way a job can be lost, doubled, or reported with the wrong
  result (see "Must never happen" in `docs/goals.md`).
- **Last run**: 2026-12-30

### The pueue boundary

- **Kind**: inside
- **Look at**: `src/pueue.rs`, `src/daemon.rs` and the pinned crates `pueue` and
  `pueue-lib`.
- **Looking for**: what is assumed about the daemon but not checked, what a newer version
  of the crates would break or fix, and whether pueue is still maintained.
- **Last run**: 2026-12-30

### Docs against code

- **Kind**: inside
- **Look at**: each feature doc and the README, checked against what the binary really
  does.
- **Looking for**: any statement that is not true, and any behaviour that is not
  written down.
- **Last run**: 2026-12-29

## Topics

One-off questions. These are taken before any track, top first. Anyone may add one;
the researcher deletes a topic when its finding is written.

None now.

## Findings

One line per finding, newest first: the date, the track or topic, the question, and a
link to the finding. Read this before starting, so that research builds on what is
known and does not repeat it.

- 2026-12-30, track use it as an agent: an agent puts `qrun run --` in front of an ordinary project's command; is it queued, and do the 60 lines say why a suite failed? [Finding](2026-12-30-a-first-job-in-an-ordinary-project.md)
- 2026-12-30, track the pueue boundary: all jobs go through one daemon and one queue file; what does that mean for a stranger that no page says? [Finding](2026-12-30-what-the-daemon-holds-for-everybody.md)
- 2026-12-30, track races and identity: when does a caller that is attached to a running or waiting job get a result of something else than it asked for? [Finding](2026-12-30-a-shared-job-and-later-edits.md)
- 2026-12-30, track benchmark isolation: an agent compares two versions the way the README says; can it trust the number? [Finding](2026-12-30-the-readmes-own-comparison.md)
- 2026-12-30, tune-up: what do building, testing and waiting cost, and what should run when? [Finding](2026-12-30-tune-up.md)
- 2026-12-29, track CLI release practice: what will strangers build on from 0.2.0 on, is each of it the way we want it, and does a waiting queue survive the way to the next version and back? [Finding](2026-12-29-what-binds-us-after-the-release.md)
- 2026-12-29, track agent harness conventions: what does each well-known harness do with a tool that takes long, and does `docs/agents.md` still say it rightly? [Finding](2026-12-29-harnesses-that-kill-a-wait.md)
- 2026-12-29, asked for by the orchestrator: what do six bug hunters find before the first release, and what of it has to be mended first? [Finding](2026-12-29-bug-hunt-before-the-first-release.md)
- 2026-12-29, track job queues: how do others move a job to the front or let long jobs go last, what went wrong there, and what does it mean for `bump` and `--low`? [Finding](2026-12-29-moving-a-job-to-the-front.md)
- 2026-12-29, track docs against code: before the first release, what do the feature docs, the architecture, the help and the manifest say that is not so, and what can a stranger meet that no doc names? [Finding](2026-12-29-a-variable-with-a-space.md)
- 2026-12-28, track use it as an agent: do agents that get only the block for agents do what it says, and do they poll? [Finding](2026-12-28-five-agents-with-only-the-block.md)
- 2026-12-27, track the pueue boundary: what can later versions no longer change once 0.2.0 is out, and what happens when a second version, also one with another pueue, meets it? [Finding](2026-12-27-what-0-2-0-fixes-for-good.md)
- 2026-12-27, track benchmark isolation: what is most likely to spoil a benchmark for a stranger who follows our text, although no two jobs overlap? [Finding](2026-12-27-a-build-beside-the-benchmark.md)
- 2026-12-27, track agent harness conventions: is what we tell people about each harness still true, and does one of them make a wait cheaper or more certain now? [Finding](2026-12-27-one-wait-in-one-turn.md)
- 2026-12-27, track CLI release practice: what can go wrong in a stranger's first install, and what can a release not take back? [Finding](2026-12-27-a-strangers-first-install.md)
- 2026-12-27, track races and identity: after milestone 2, where can two jobs of one group still overlap, or one job run twice or get another's result? [Finding](2026-12-27-where-two-jobs-still-overlap.md)
- 2026-12-26, topic (raised by the human): can a job on macOS be responsible for itself, so that a permission such as screen recording goes to its own program and not to `qrun`? [Finding](2026-12-26-permission-for-the-jobs-own-program.md)
- 2026-12-26, track job queues: how do qex and the other new queues for agents solve what qrun solves: one wait, no overlap, a stopped wait, agents that must learn to use it? [Finding](2026-12-26-other-queues-for-agents.md)
- 2026-12-26, track docs against code: do the decisions that wait for the human, the README and the docs of the commands still say what the program does? [Finding](2026-12-26-decisions-to-review-against-the-program.md)
- 2026-12-26, track use it as an agent: what does an agent that knows only the README get back, also for its wrong calls, that is wrong, misleading or too long? [Finding](2026-12-26-a-day-with-only-the-readme.md)
- 2026-12-25, track benchmark isolation: how does an agent learn that the machine was not quiet while its benchmark ran, and which part of that is qrun's? [Finding](2026-12-25-telling-that-the-machine-was-busy.md)
- 2026-12-25, topic: what should happen to a job when its `run` or `wait` was stopped and nobody waits for it any more? [Finding](2026-12-25-a-job-nobody-waits-for.md)
- 2026-12-25, track CLI release practice: do the builds we plan to release behave as the one that CI tests? [Finding](2026-12-25-released-build-against-the-tested-one.md)
- 2026-12-25, track agent harness conventions: what does a harness send when it ends, interrupts or moves a `run` or `wait`, and does the job survive it? [Finding](2026-12-25-when-a-harness-stops-a-wait.md)
- 2026-12-25, track the pueue boundary: which reliances of qrun on the inside of pueue would break without a test that fails? [Finding](2026-12-25-what-breaks-if-pueue-changes.md)
- 2026-12-24, track docs against code: do the README, its block for agents and the feature docs still agree with the program? [Finding](2026-12-24-instructions-block-against-the-program.md)
- 2026-12-24, track races and identity: has the work of a cancelled or killed job really stopped before the next one starts? [Finding](2026-12-24-cancelled-job-goes-on.md)
- 2026-12-24, topic: can a queued job use Documents, Desktop and Downloads on macOS? [Finding](2026-12-24-macos-protected-folders.md)
- 2026-12-24, topic: can the daemon refuse callers that are inside a sandbox, can they get around it, and what does it cost? [Finding](2026-12-24-refusing-sandboxed-callers.md)
- 2026-12-24, track job queues: where do task-spooler, nq, `sem` and `flock` let two jobs overlap, does qrun do the same, and what do they offer against a long or hung job? [Finding](2026-12-24-what-names-the-queue.md)
- 2026-12-24, track use it as an agent: how do the refusals, the bounded output, `cancel`, a crash and the idle end work together when a job itself calls qrun? [Finding](2026-12-24-jobs-that-call-qrun.md)
- 2026-12-24, track benchmark isolation: what, beyond not overlapping in one group, can still make a queued benchmark wrong, and which part of it is qrun's? [Finding](2026-12-24-benchmark-isolation.md)
- 2026-12-24, track CLI release practice: what is the simplest sound way to release qrun, and does each way to install or upgrade work while the daemon runs? [Finding](2026-12-24-release-path.md)
- 2026-12-24, track agent harness conventions: what happens to a long `run` or `wait` in each harness, and are the README's instructions true there? [Finding](2026-12-24-waiting-in-each-harness.md)
- 2026-12-24, track the pueue boundary: what does qrun assume about the built-in pueue without checking it, and is what it is built on maintained? [Finding](2026-12-24-pueue-boundary.md)
- 2026-12-24, track docs against code: which statements in the README and the feature docs are not true of the binary, and what is not written down? [Finding](2026-12-24-docs-against-code.md)
- 2026-12-24, track use it as an agent: what does an agent get back that is wrong, confusing or too long? [Finding](2026-12-24-use-it-as-an-agent.md)
- 2026-12-24, track races and identity: can one qrun process get, or end, the job of another? [Finding](2026-12-24-one-id-two-jobs.md)
- 2026-12-24, track job queues: which faults of the built-in pueue can hang the queue, lose or double a job, or report a wrong result? [Finding](2026-12-24-pueue-faults-that-reach-qrun.md)
- 2026-12-24, topic: what do agent sandboxes allow, what must a user open for qrun, and what does that expose? [Finding](2026-12-24-agent-sandboxes.md)
- 2026-12-24, ticket 2026-12-24-prove-built-in-daemon: does pueue's daemon run inside our own binary, what does it cost, and what is left after a crash? [Finding](2026-12-24-built-in-daemon-proof.md)
- 2026-12-24, raised by the human: do queued jobs get less CPU than a shell on macOS, and is pueue to blame? [Finding](2026-12-24-queued-job-priority.md)
- 2026-12-24, spec interview: name, pueue versions, Linux, edge cases and release options. [Finding](2026-12-24-spec-research.md)
