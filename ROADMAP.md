# Roadmap

What the project sets out to achieve, in the order it is built. The human owns this
file: the milestones are theirs, at whatever size suits them. Every ticket names one
milestone, and work is taken from the earliest milestone that is not signed off.

A milestone is also the human's review gate (L13). When its tickets are done, the loop
builds a review pack in `milestones/` and waits for a sign-off before it starts the
next one.

`Planned` is the date the milestone's tickets were written. They are written when the
milestone becomes current, not before. `Signed off` is the date the human approved the
milestone, or `unattended <date>` when the loop runs without the pause.

## Milestones

<!-- One section per milestone, in build order. -->

### 1. Agreed behaviour

- **Goal**: qrun has its final name and its own daemon, and behaves as the feature docs
  say. The five changes the human chose on 2026-12-24 are built, each with tests.
- **Done when**:
  - the tool is called `qrun` everywhere in code, tests and README
    ([decision](docs/decisions/2026-12-24-rename-to-qrun.md));
  - one binary is enough: with no `pueue` on `PATH` and a fresh `QRUN_HOME`, the first
    `qrun run` from an ordinary shell (not inside an agent's sandbox) works with no
    setup, and on macOS a queued job has the priority of an ordinary shell
    ([daemon](docs/features/daemon.md));
  - when the daemon is killed hard while a job runs, that job's processes are gone before
    the next queued job starts, and no queued job is lost
    ([decision](docs/decisions/2026-12-24-crash-fix-in-milestone-1.md));
  - an id that `submit` or `run` has printed never comes to mean another job, so `wait`,
    `log` and `cancel` cannot act on somebody else's
    ([decision](docs/decisions/2026-12-24-own-job-numbers-in-milestone-1.md));
  - the loop queues its heavy commands through `scripts/q`, which uses the qrun built
    from `main` when it works ([decision](docs/decisions/2026-12-24-dogfood-the-queue.md));
  - the config file sets a group's limit on every queueing command
    ([groups](docs/features/groups.md));
  - a `run` or `wait` whose queued task is cancelled prints the `cancelled` result
    line and exits 130, and `cancel` saves that result
    ([cancel](docs/features/cancel.md));
  - `wait` and `log` print the "saved result of task" line when answering from a
    saved result ([log](docs/features/log.md));
  - `submit` prints the "queued" note on stderr
    ([submit and wait](docs/features/submit-wait.md));
  - a repeated `status` with nothing changed prints the one "do not poll" line
    ([status](docs/features/status.md));
  - each of the five has a test that failed before the change, and the README matches.
- **Shown by**: a terminal transcript of each of the five behaviours, before and
  after, with exit codes; a first `qrun run` with no `pueue` on `PATH`, with the job's
  priority; the daemon killed hard while one job runs and another waits, with timestamps
  showing no overlap; a `wait` and a `cancel` on a collected job while another agent's job
  runs; and the overlap demo: two benchmark runs started at the same
  moment through qrun, with timestamps showing they ran one after the other, beside
  the same two started directly and overlapping.
- **Planned**: 2026-12-24
- **Signed off**: 2026-12-24

### 2. Hardened

- **Goal**: what exists is solid. Every behaviour a feature doc states has a test,
  the known edge cases are fixed, and the suite passes on macOS and Linux in CI.
- **Done when**:
  - every statement of behaviour in `docs/features/` is covered by a named test;
  - none of the "Must never happen" items in [goals](docs/goals.md) can be produced by
    the cases the research audit lists (races, reused ids, cancel during wait, killed
    `run`, odd output);
  - the built-in daemon works on Linux, with and without systemd, also after a
    crash;
  - CI on GitHub runs build, tests, clippy and fmt on macOS and
    Linux, and is green.
- **Shown by**: command transcripts of each fixed edge case, before and after; the
  overlap demo run on Linux as well as macOS.
- **Planned**: 2026-12-24
- **Signed off**: 2026-12-26

### 3. Released

- **Goal**: anyone can install qrun in one command on macOS or Linux and have an
  agent using it without learning pueue.
- **Done when**:
  - the repository is public under the MIT licence;
  - `cargo install qrun` works from crates.io, and prebuilt binaries install in one
    command (a Homebrew tap or an install script);
  - a command prints the agent instructions block, and the docs cover Claude Code,
    Codex, Cursor and others;
  - the README is written for someone who has never seen the project.
- **Shown by**: a transcript of installing qrun and running a first job on a clean
  macOS machine and a clean Linux container; the overlap demo run from that install.
- **Planned**: 2026-12-26
- **Signed off**: not yet

### 4. After the release

- **Goal**: the small faults known when 0.2.0 came out are gone, and the queue can be steered: a waiting job moved up, a job run
  with low priority, a queue paused and resumed.
- **Done when**:
  - each ticket that was moved here on 2026-12-30 is done or was turned down by the human;
  - `bump`, `--low` and `pause`/`resume`, chosen by the human on 2026-12-29 and 2026-12-30, are planned together and built.
- **Shown by**: a transcript of each new command with two agents' jobs in the queue, and the list of what was fixed.
- **Planned**: not yet
- **Signed off**: not yet
