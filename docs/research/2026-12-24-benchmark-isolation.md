# What still makes a queued benchmark wrong

Date 2026-12-24. Track: Benchmark isolation. The question: once two benchmarks no longer overlap in one
group, what can still make the result wrong, what do benchmark tools do about it, and which part of that
could be qrun's? Builds on [queued job priority](2026-12-24-queued-job-priority.md), which covers CPU
priority and is not repeated here.

## Answer

| | What can go wrong | Who can deal with it | Goes to |
|---|---|---|---|
| 1 | A job of another group runs beside the benchmark. No page says so, and the README says that jobs "run one at a time" | the docs; perhaps qrun | ticket `2026-12-24-say-that-groups-overlap.md`; idea |
| 2 | Builds that agents run "outside the queue", as our instructions tell them to, run beside it too | the instructions | idea |
| 3 | The computer goes to sleep while a job runs | qrun could prevent it | idea |
| 4 | Nothing in the result shows that something else used the CPU | qrun could measure it | idea |
| 5 | Cold caches, a random slow run | the benchmark tool (warm-up, repeats) | nothing to do |
| 6 | CPU frequency, turbo, reserved cores, memory layout | the owner of the machine: mostly root, mostly Linux | nothing to do |

## How this was found

Docs and source were read on 2026-12-24 (links below), most of them through a tool that summarises, so
this is not a line-by-line reading. qrun's code and pueue 4.0.5's were read directly.

**No new trial was run.** A set of short trials was prepared (two groups at once, a meter for foreign CPU
use, power assertions of a job). The safety check of the agent's harness refused the command, and it was
not tried again in another form. What is untested is marked so.

## 1. Groups do not know of each other

The limit belongs to a group ([groups](../features/groups.md)). Two groups with limit 1 therefore run two
jobs at once. That it happens can be seen in an [earlier trial](2026-12-24-pueue-faults-that-reach-qrun.md)
(part 2): job 0 in one group and job 1 in another were both running when the daemon failed, each for 3.6 s.

What it costs when both jobs want every core is known from the
[overlap demo](../../milestones/1-agreed-behaviour/REPORT.md): 5.8 s and 5.9 s together, 3.1 s and 3.0 s
one after the other. The demo overlaps by leaving qrun out, not by using two groups, but the two jobs
share the machine in the same way.

The README's example config has the groups `gpu = 1` and `cpu = 2`. Someone who copies it and puts
benchmarks in `heavy` gets three queues that disturb each other. Neither the README nor `groups.md` warns
of it.

Others have a way to say "nothing beside this one":

- Bazel: a test with the tag `exclusive` runs with no other test at the same time, after all builds and
  the other tests are done ([docs](https://bazel.build/reference/be/common-definitions)).
- cargo-nextest: `threads-required = "num-test-threads"` makes one test take every slot
  ([docs](https://nexte.st/docs/configuration/threads-required/)).

qrun has no such way except to put everything heavy into one group. That is simple and works today. An
exclusive group would need a rule between groups, which qrun would have to add on top of pueue's limits;
that goes against priority 3 in [goals](../goals.md), "stay a thin layer".

## 2. Builds outside the queue

The instructions block tells agents to compile outside the queue. That keeps the queue short, and for test
suites it is right. But a compiler uses many cores, so agent B's build disturbs agent A's queued benchmark
as a second benchmark would. The advice serves a short queue and the goal asks for trustworthy results;
for benchmarks the two pull apart. How often it happens, and by how much it changes a result, was not
measured.

Two pieces of advice would help at no cost in code:

- Where benchmarks matter, builds go through the queue too, in the same group.
- To compare A with B, run both in one job (one `hyperfine 'A' 'B'`, or one script), not in two. Between
  two queued jobs any amount of time and other work can pass.

## 3. Sleep

- `qrun` and pueue contain no call that keeps the computer awake (searched for `caffeinate`, `IOPM`,
  `inhibit` in pueue 4.0.5, pueue-lib 0.32.0 and `src/`).
- `ran` is the end time minus the start time, both read with `Local::now()` (pueue's `spawn.rs` and
  `finish.rs`, qrun's `secs_between` in `src/cmd.rs`). That is the clock on the wall, so time asleep should
  be counted as run time. Read from the source, not provoked.
- The harnesses differ. Codex has `features.prevent_idle_sleep`, experimental and off by default, and only
  for "while a turn is actively running"
  ([reference](https://learn.chatgpt.com/docs/config-file/config-reference)). Claude Code was seen to hold
  `caffeinate -i -t 300` during sessions
  ([a user's report](https://github.com/anthropics/claude-code/issues/64522)). Whether it does so while an
  agent has stopped and waits for a background `qrun wait` is not known.

So an agent that queues a long job and stops, as we ask, may leave a job on a computer that falls asleep.
macOS has `caffeinate -i COMMAND`, which prevents idle sleep for as long as the command runs (`man
caffeinate`); systemd has `systemd-inhibit COMMAND`
([man page](https://www.freedesktop.org/software/systemd/man/latest/systemd-inhibit.html)). Today a user
can write `qrun run -- caffeinate -i CMD`. That this works from the daemon was not tried.

## 4. Showing that a run was disturbed

What the tools do:

- hyperfine warns when the first run is an outlier, and suggests a quiet system or warm-up runs
  ([source](https://github.com/sharkdp/hyperfine/blob/master/src/output/warnings.rs)).
- Google Benchmark prints the load average above its results, and warns when CPU scaling or address
  randomisation is on ([source](https://github.com/google/benchmark/blob/main/src/reporter.cc)).
- Its guide advises, for Android, not to rely on the load average but to read the busy share of the CPU
  twice and take the difference
  ([guide](https://github.com/google/benchmark/blob/main/docs/reducing_variance.md)).
- Criterion's FAQ names competing processes and power saving as causes of false changes, and advises
  against trusting timings from cloud CI ([FAQ](https://criterion-rs.github.io/book/faq.html)).

For a queue the load average is worse still: it looks back over a minute or more, so at the start of a job
it mostly shows the job before it, and at the end the job itself.

The difference method fits: CPU time used by the whole machine between the start and the end of a job,
minus the CPU time of the job, is what everything else used. The machine's part is one system call at each
end. The job's part is the hard one: pueue collects the ended process, and qrun's wrapper becomes the job
(`exec` in `src/jobs.rs`), so nothing of ours is left to ask. Untested.

A smaller step needs no measuring: the daemon can note which jobs of other groups ran during a job. (It
forgets a finished job once its result is read, so it would have to note this while they run.) It sees
only qrun's own jobs, not builds outside the queue.

## 5 and 6. What is not qrun's to do

- Warm-up and repeats belong to the tool that takes the time. hyperfine has `--warmup` and `--prepare`;
  pyperf drops a warm-up value in each of 20 processes
  ([runner](https://pyperf.readthedocs.io/en/latest/runner.html)).
- Fixed frequency, no turbo, reserved cores (`cset shield`), one thread per core: LLVM's guide
  ([docs](https://llvm.org/docs/Benchmarking.html)) and `pyperf system tune`
  ([docs](https://pyperf.readthedocs.io/en/latest/system.html)) do this by writing to `/sys` and `/proc`
  on Linux. It changes the whole machine.
- On Apple silicon, Apple's guide offers quality-of-service classes, with which the system chooses the kind
  of core, and names no way to choose a core
  ([guide](https://developer.apple.com/documentation/apple-silicon/tuning-your-code-s-performance-for-apple-silicon)).
  The daemon's `ProcessType` `Interactive` already covers what qrun can do there.

## What it means for qrun

The docs gap in part 1 is a ticket. The rest are ideas for the human in [knowledge](../knowledge.md), as
the agenda asks. In the order of what they give for their cost: the advice for benchmarks (words only),
keeping the computer awake, the note on a disturbed run, the exclusive group.

## Uncertain

- Everything marked untested above. The first thing to try is the meter of part 4, with one known loop
  running beside a job.
- Linux: nothing was tried.
- Memory bandwidth, disk and heat also carry over from one job to the next. Not studied.
